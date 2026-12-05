// scriptvox serve: the page. All data comes from /v1 with the token in a header; text goes in with textContent only.
"use strict";
(function () {
  const h = location.hash.match(/t=([0-9a-f]{64})/);
  if (h) {
    sessionStorage.setItem("svx", h[1]);
    history.replaceState(null, "", "/");
  }
  const token = sessionStorage.getItem("svx") || "";
  const $ = (id) => document.getElementById(id);
  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  };
  const say = (t) => { $("msg").textContent = t; };
  const PX = 40; // pixels for one second on the timeline
  let runs = [], cur = null, scenes = [], base = {}, takes = [], pick = {}, plan = null;
  // The project of `serve --projects`: every call names it; the server serves only the folders it was given.
  let proj = "";
  const pq = () => (proj ? "&project=" + encodeURIComponent(proj) : "");

  async function api(path, body) {
    const o = { headers: { Authorization: "Bearer " + token } };
    if (body !== undefined) {
      o.method = "POST";
      o.headers["Content-Type"] = "application/json";
      o.body = JSON.stringify(body);
    }
    if (proj) path += (path.includes("?") ? "&" : "?") + "project=" + encodeURIComponent(proj);
    const r = await fetch(path, o);
    let v = {};
    try { v = await r.json(); } catch (e) { v = {}; }
    return { status: r.status, v };
  }

  async function loadProjects() {
    const { status, v } = await api("/v1/projects");
    const list = status === 200 ? v.projects || [] : [];
    $("projbox").hidden = list.length < 2;
    if (!proj && list.length) proj = list[0].name;
    const box = $("projects");
    box.textContent = "";
    for (const p of list) {
      const b = el("button", p.name === proj ? "on" : "");
      const n = Object.values(p.runs || {}).reduce((a, x) => a + x, 0);
      b.append(el("span", "", p.name), el("span", "pill", n + " runs"));
      b.onclick = () => {
        proj = p.name;
        cur = null;
        $("title").textContent = p.name;
        $("v").removeAttribute("src");
        $("tl").textContent = "";
        $("caps").textContent = "";
        $("board").hidden = true;
        loadProjects();
        loadRuns();
      };
      box.append(b);
    }
  }

  async function loadRuns() {
    const { status, v } = await api("/v1/runs");
    if (status !== 200) { say("No access: open the address that `scriptvox serve` printed."); return; }
    runs = v.runs || [];
    const box = $("runs");
    box.textContent = "";
    for (const r of runs) {
      const b = el("button", r.id === (cur && cur.run.id) ? "on" : "");
      b.append(el("span", "", r.id), el("span", "pill " + (r.status === "ok" ? "ok" : r.status === "running" ? "running" : "bad"), r.status));
      b.onclick = () => open(r.id);
      box.append(b);
    }
  }

  const isClip = (m) => typeof m === "string" && /\.(mp4|mov|webm|mkv)$/i.test(m);

  async function open(id) {
    const { status, v } = await api("/v1/runs/" + encodeURIComponent(id));
    if (status !== 200) { say("Cannot read run " + id); return; }
    cur = v;
    base = v.brief || {};
    // Each scene keeps its number in the run: the edits go to `scriptvox timeline` by those numbers.
    scenes = JSON.parse(JSON.stringify(base.scenes || [])).map((s, i) => Object.assign(s, { _n: i + 1 }));
    takes = Array.isArray(v.takes) ? v.takes : [];
    pick = {};
    plan = null;
    $("approve").hidden = true;
    $("title").textContent = id + "  ";
    $("title").append(el("span", "pill " + (v.run.status === "ok" ? "ok" : v.run.status === "running" ? "running" : "bad"), v.run.status));
    $("cancel").hidden = v.run.status !== "running";
    const vid = $("v");
    if (v.run.video) vid.src = "/v1/runs/" + encodeURIComponent(id) + "/files/video?t=" + token + pq();
    else vid.removeAttribute("src");
    drawBoard(v.storyboard);
    draw();
    loadCues(id);
    say(scenes.length ? "Drag a scene to move it. Drag the blue edges of a clip to trim it. Then Make again." : "This run has no scenes to edit.");
    loadRuns();
  }

  // The stills of a `make --storyboard` run, each as it lands; a scene still to come shows its number only.
  function drawBoard(board) {
    const box = $("board");
    box.textContent = "";
    box.hidden = !Array.isArray(board);
    if (box.hidden) return;
    for (const s of board) {
      const f = el("figure");
      if (s.done) {
        const img = el("img");
        img.alt = "scene " + s.scene;
        img.src = "/v1/runs/" + encodeURIComponent(cur.run.id) + "/files/still-" + s.scene + "?t=" + token + pq();
        f.append(img);
      } else {
        f.append(el("div", "wait", "making ..."));
      }
      f.append(el("figcaption", "", "Scene " + s.scene));
      box.append(f);
    }
  }

  function lengths() {
    const starts = Array.isArray(cur.starts) ? cur.starts : [];
    const total = (cur.result && cur.result.metrics && cur.result.metrics.duration_s) || 0;
    return scenes.map((s, i) => {
      const a = starts[i], b = i + 1 < starts.length ? starts[i + 1] : total;
      return typeof a === "number" && b > a ? b - a : (s.seconds || 3);
    });
  }

  function draw() {
    const tl = $("tl");
    tl.textContent = "";
    const len = lengths();
    let from = null;
    scenes.forEach((s, i) => {
      const b = el("div", "blk");
      b.style.width = Math.max(110, len[i] * PX) + "px";
      b.draggable = true;
      b.append(el("div", "n", "Scene " + (i + 1) + " · " + len[i].toFixed(1) + " s"));
      const t = el("textarea");
      t.rows = 3;
      t.value = s.script || "";
      t.oninput = () => { s.script = t.value; };
      t.draggable = false;
      b.append(t);
      const mine = takes.filter((x) => x.scene === s._n);
      if (mine.length > 1) {
        const sel = el("select");
        for (const x of mine) {
          const o = el("option", "", "take " + x.take);
          o.value = x.take;
          if (x.used) o.selected = true;
          sel.append(o);
        }
        sel.onchange = () => { pick[s._n] = sel.value; };
        b.append(sel);
      }
      const wordless = !s.script && typeof s.seconds === "number";
      if (isClip(s.media) || wordless) {
        const info = el("div", "trim");
        const show = () => {
          info.textContent = isClip(s.media)
            ? "clip " + (s.media_from || 0).toFixed(1) + " to " + (s.media_to !== undefined ? s.media_to.toFixed(1) : "end") + " s"
            : s.seconds.toFixed(1) + " s";
        };
        show();
        b.append(info);
        for (const side of isClip(s.media) ? ["l", "r"] : ["r"]) {
          const hd = el("div", "h " + side);
          hd.draggable = false;
          hd.onpointerdown = (e) => {
            e.preventDefault();
            hd.setPointerCapture(e.pointerId);
            const x0 = e.clientX, f0 = s.media_from || 0, t0 = s.media_to !== undefined ? s.media_to : f0 + len[i], s0 = s.seconds;
            hd.onpointermove = (m) => {
              const d = (m.clientX - x0) / PX;
              if (!isClip(s.media)) s.seconds = Math.max(0.2, Math.round((s0 + d) * 10) / 10);
              else if (side === "l") s.media_from = Math.max(0, Math.min(t0 - 0.2, Math.round((f0 + d) * 10) / 10));
              else s.media_to = Math.max(f0 + 0.2, Math.round((t0 + d) * 10) / 10);
              show();
            };
            hd.onpointerup = () => { hd.onpointermove = null; };
          };
          b.append(hd);
        }
      }
      b.ondragstart = (e) => { from = i; b.classList.add("drag"); e.dataTransfer.effectAllowed = "move"; };
      b.ondragend = () => b.classList.remove("drag");
      b.ondragover = (e) => { e.preventDefault(); b.classList.add("over"); };
      b.ondragleave = () => b.classList.remove("over");
      b.ondrop = (e) => {
        e.preventDefault();
        if (from === null || from === i) return;
        const [m] = scenes.splice(from, 1);
        scenes.splice(i, 0, m);
        from = null;
        draw();
      };
      tl.append(b);
    });
  }

  // The captions of the open run, from `scriptvox captions <run>`: each cue's start, end and text, by its number.
  let cues = [];
  async function loadCues(id) {
    const box = $("caps");
    box.textContent = "";
    cues = [];
    const { status, v } = await api("/v1/runs/" + encodeURIComponent(id) + "/captions");
    $("savecaps").hidden = status !== 200;
    if (status !== 200 || !cur || cur.run.id !== id) return;
    cues = (v.cues || []).map((c) => Object.assign({}, c, { _s: c.start, _e: c.end, _t: c.text, _x: false }));
    // The sound as a picture, each cue a box over it at its time.
    const total = (cur.result && cur.result.metrics && cur.result.metrics.duration_s) || 0;
    if (total > 0) {
      const w = el("div", "wave");
      const img = el("img");
      img.alt = "the sound of the run";
      img.src = "/v1/runs/" + encodeURIComponent(id) + "/files/wave?t=" + token + pq();
      w.append(img);
      for (const c of cues) {
        const b = el("div", "cb", String(c.cue));
        b.style.left = (100 * c.start / total) + "%";
        b.style.width = (100 * (c.end - c.start) / total) + "%";
        b.title = c.text;
        w.append(b);
      }
      box.append(w);
    }
    for (const c of cues) {
      const row = el("div", "cue");
      row.append(el("span", "n", String(c.cue)));
      const num = (key) => {
        const i = el("input");
        i.type = "number"; i.step = "0.01"; i.min = "0"; i.value = c[key];
        i.oninput = () => { c[key] = Number(i.value); };
        return i;
      };
      const t = el("input");
      t.type = "text"; t.value = c.text.replace(/\n/g, " ");
      t.oninput = () => { c.text = t.value; };
      const x = el("input");
      x.type = "checkbox"; x.title = "remove";
      x.onchange = () => { c._x = x.checked; };
      row.append(num("start"), num("end"), t, x);
      box.append(row);
    }
  }
  $("savecaps").onclick = async () => {
    if (!cur) return;
    const ed = { text: {}, time: {}, remove: [] };
    for (const c of cues) {
      if (c._x) { ed.remove.push(c.cue); continue; }
      if (c.text !== c._t.replace(/\n/g, " ")) ed.text[c.cue] = c.text;
      if (c.start !== c._s || c.end !== c._e) ed.time[c.cue] = [c.start, c.end];
    }
    say("Working ...");
    const { status, v } = await api("/v1/runs/" + encodeURIComponent(cur.run.id) + "/captions", ed);
    show(status, v);
  };

  function show(status, v) {
    if (status === 402 && v.plan_id) {
      plan = v.plan_id;
      const cost = (v.metrics && v.metrics.cost_usd) || 0;
      $("approve").textContent = "Approve $" + Number(cost).toFixed(2);
      $("approve").hidden = false;
      say("This costs money. Look at the price, then approve, or change the scenes.");
      return;
    }
    $("approve").hidden = true;
    if (v.ok === false) { say("Stopped: " + ((v.error && v.error.message) || status)); return; }
    say("Started: " + (v.run_id || "") + ". The list shows when it is done.");
    if (v.run_id) setTimeout(() => open(v.run_id), 800);
  }

  $("make").onclick = async () => {
    if (!cur) return;
    // Only what changed, by the run's scene numbers: the same edits an agent gives `scriptvox timeline`.
    const orig = base.scenes || [];
    const ed = { order: scenes.map((s) => s._n), trim: {}, seconds: {}, text: {}, take: {} };
    for (const s of scenes) {
      const o = orig[s._n - 1] || {};
      if ((s.script || "") !== (o.script || "")) ed.text[s._n] = s.script || "";
      if (s.media_from !== o.media_from || s.media_to !== o.media_to) ed.trim[s._n] = [s.media_from || 0, s.media_to === undefined ? null : s.media_to];
      if (s.seconds !== o.seconds && typeof s.seconds === "number") ed.seconds[s._n] = s.seconds;
    }
    for (const k of Object.keys(pick)) {
      const used = takes.find((x) => x.scene === Number(k) && x.used);
      if (!used || String(used.take) !== String(pick[k])) ed.take[k] = Number(pick[k]);
    }
    if (ed.order.every((n, i) => n === i + 1)) delete ed.order;
    say("Working ...");
    const { status, v } = await api("/v1/runs/" + encodeURIComponent(cur.run.id) + "/timeline", ed);
    show(status, v);
  };
  $("approve").onclick = async () => {
    if (!plan) return;
    $("approve").hidden = true;
    say("Approved. Working ...");
    const { status, v } = await api("/v1/plans/" + encodeURIComponent(plan) + "/approve", {});
    plan = null;
    show(status, v);
  };
  $("cancel").onclick = async () => {
    if (!cur) return;
    const { v } = await api("/v1/runs/" + encodeURIComponent(cur.run.id) + "/cancel", {});
    say(v.ok === false ? "Cancel: " + ((v.error && v.error.message) || "") : "Cancelled.");
    open(cur.run.id);
  };

  // The chat: each message goes to POST /v1/chat with the conversation so far. The server asks the user's text row,
  // runs a read-only tool it names through POST /v1/tools/{name}, and sends back the new turns. A tool that writes
  // comes back as a proposal: it runs only when the person presses its Run button (POST /v1/chat with its confirm id).
  let convo = [], chatPlan = null, chatMsg = "";
  function turn(t) {
    const log = $("log");
    let line;
    if (t.role === "user") line = el("div", "you", t.text);
    else if (t.role === "agent") line = el("div", "agent", t.text);
    else if (t.role === "proposed") {
      line = el("div", "tool", "proposed " + t.tool + " " + JSON.stringify(t.args) + " ");
      const run = el("button", "warn", "Run");
      run.onclick = async () => {
        run.disabled = true;
        const { status, v } = await api("/v1/chat", { confirm: t.confirm });
        if (status !== 200) {
          $("log").append(el("div", "tool", "Stopped: " + ((v.error && v.error.message) || status)));
          return;
        }
        await shown(v);
      };
      line.append(run);
    } else {
      const r = t.result || {};
      const what = t.status === 402 ? "needs approval" : r.ok === false ? "refused: " + ((r.error && r.error.message) || t.status) : "ok" + (r.run_id ? ", run " + r.run_id : "");
      line = el("div", "tool", "ran " + t.tool + ": " + what);
    }
    log.append(line);
    log.scrollTop = log.scrollHeight;
  }
  async function send(msg, approve) {
    $("send").disabled = true;
    $("capprove").hidden = true;
    const wait = el("div", "tool", "working ...");
    $("log").append(wait);
    const body = { message: msg, messages: convo };
    if (cur) body.run = cur.run.id;
    if (approve) body.approve = approve;
    const { status, v } = await api("/v1/chat", body);
    wait.remove();
    $("send").disabled = false;
    if (status === 402 && v.chat_plan) {
      chatPlan = v.plan_id;
      chatMsg = msg;
      const cost = (v.metrics && v.metrics.cost_usd) || 0;
      $("capprove").textContent = cost > 0 ? "Approve the text calls, at most $" + Number(cost).toFixed(2) : "Approve the text calls (price not known)";
      $("capprove").hidden = false;
      $("log").append(el("div", "tool", (v.error && v.error.message) || "The text row needs an approval."));
      return;
    }
    if (status !== 200) {
      $("log").append(el("div", "tool", "Stopped: " + ((v.error && v.error.message) || status)));
      return;
    }
    await shown(v);
  }
  async function shown(v) {
    for (const t of v.turns || []) { convo.push(t); turn(t); }
    if (v.held && v.held.plan_id) show(402, { plan_id: v.held.plan_id, metrics: { cost_usd: v.held.cost_usd } });
    await loadRuns();
    if (v.run_id) setTimeout(() => open(v.run_id), 800);
  }
  $("send").onclick = () => {
    const msg = $("ask").value.trim();
    if (!msg) return;
    $("ask").value = "";
    send(msg);
  };
  $("capprove").onclick = () => { if (chatPlan) send(chatMsg, chatPlan); chatPlan = null; };

  setInterval(async () => {
    await loadRuns();
    if (cur && cur.run.status === "running") {
      const r = runs.find((x) => x.id === cur.run.id);
      if (r && r.status !== "running") open(cur.run.id);
      else {
        // Only the stills change while it runs: the edits on the page stay.
        const { status, v } = await api("/v1/runs/" + encodeURIComponent(cur.run.id));
        if (status === 200 && cur && v.run.id === cur.run.id) {
          const was = JSON.stringify(cur.storyboard);
          cur.storyboard = v.storyboard;
          if (JSON.stringify(v.storyboard) !== was) drawBoard(v.storyboard);
        }
      }
    }
  }, 3000);
  loadProjects().then(loadRuns);
})();
