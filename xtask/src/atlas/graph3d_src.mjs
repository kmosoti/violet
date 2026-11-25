import {
  AmbientLight,
  BufferAttribute,
  BufferGeometry,
  Color,
  DirectionalLight,
  FogExp2,
  HemisphereLight,
  LineBasicMaterial,
  LineSegments,
  Mesh,
  MeshBasicMaterial,
  MeshStandardMaterial,
  PerspectiveCamera,
  Points,
  PointsMaterial,
  Raycaster,
  Scene,
  SphereGeometry,
  SRGBColorSpace,
  Vector2,
  Vector3,
  WebGLRenderer,
} from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";

const reducedMotionMq = window.matchMedia("(prefers-reduced-motion: reduce)");

function currentPalette() {
  const meta = document.querySelector('meta[name="color-scheme"]')?.content || "light dark";
  const isLight =
    meta === "light" ||
    (meta === "light dark" && !window.matchMedia("(prefers-color-scheme: dark)").matches);
  return isLight
    ? {
        bg: 0xf3efe6,
        fogDensity: 0.0014,
        edgeWiki: new Color(0x6d768d),
        edgeStudy: new Color(0x278056),
        edgeLineage: new Color(0xb86614),
        edgeDim: new Color(0xd2ccbe),
        edgeActive: new Color(0x4f46a8),
        particle: 0x4f46a8,
        halo: 0x4f46a8,
        groups: {
          root: 0x4f46a8,
          projects: 0x2563eb,
          notes: 0x1e7a48,
          violet: 0x7c5ce6,
          other: 0x64748b,
          study: 0xc2690a,
        },
      }
    : {
        bg: 0x1e2128,
        fogDensity: 0.0014,
        edgeWiki: new Color(0x555e73),
        edgeStudy: new Color(0x449a74),
        edgeLineage: new Color(0xc78f3c),
        edgeDim: new Color(0x2a2f3b),
        edgeActive: new Color(0xa59bf7),
        particle: 0xa59bf7,
        halo: 0xa59bf7,
        groups: {
          root: 0xa59bf7,
          projects: 0x7db3f8,
          notes: 0x6ee7b7,
          violet: 0xc4b5fd,
          other: 0x94a3b8,
          study: 0xf5c469,
        },
      };
}

function supportsWebGL() {
  try {
    const c = document.createElement("canvas");
    return Boolean(c.getContext("webgl2") || c.getContext("webgl"));
  } catch (_) {
    return false;
  }
}

function mountGraph3D(hostEl, graph, opts) {
  if (!supportsWebGL()) {
    return window.VioletAtlasGraph.mountGraph(hostEl, graph, opts);
  }

  const height = opts.height || 560;
  const onSelect = opts.onSelect || (() => {});
  const onActivate = opts.onActivate || (() => {});
  const centerId = opts.centerId || null;

  hostEl.replaceChildren();
  const wrap = document.createElement("div");
  wrap.className = "graph-canvas-wrap graph-3d-wrap";
  wrap.style.height = height + "px";

  const labelLayer = document.createElement("div");
  labelLayer.className = "graph-labels";
  labelLayer.setAttribute("aria-hidden", "true");

  const hud = document.createElement("div");
  hud.className = "graph-hud";

  const pauseBtn = document.createElement("button");
  pauseBtn.type = "button";
  pauseBtn.className = "pill";

  const orbitBtn = document.createElement("button");
  orbitBtn.type = "button";
  orbitBtn.className = "pill";

  const resetBtn = document.createElement("button");
  resetBtn.type = "button";
  resetBtn.className = "pill";
  resetBtn.textContent = "Reset 3D view";

  hud.append(pauseBtn, orbitBtn, resetBtn);

  const statusLine = document.createElement("div");
  statusLine.className = "graph-status";
  statusLine.textContent =
    "Three.js 3D · " +
    graph.nodes.length +
    " nodes · " +
    graph.edges.length +
    " links · drag to orbit · right-drag to pan · scroll to zoom";

  wrap.append(labelLayer, hud, statusLine);
  hostEl.appendChild(wrap);

  let width = Math.max(320, wrap.clientWidth || 720);
  let pal = currentPalette();

  const scene = new Scene();
  scene.background = new Color(pal.bg);
  scene.fog = new FogExp2(pal.bg, pal.fogDensity);

  const camera = new PerspectiveCamera(46, width / height, 1, 2400);
  const initialDist = graph.nodes.length < 30 ? 220 : 390;
  camera.position.set(0, initialDist * 0.28, initialDist);

  let renderer;
  try {
    renderer = new WebGLRenderer({ antialias: true, powerPreference: "high-performance" });
  } catch (_) {
    return window.VioletAtlasGraph.mountGraph(hostEl, graph, opts);
  }
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setSize(width, height);
  renderer.outputColorSpace = SRGBColorSpace;
  renderer.domElement.className = "graph-canvas";
  renderer.domElement.setAttribute("role", "img");
  renderer.domElement.setAttribute(
    "aria-label",
    opts.ariaLabel || "Interactive Three.js 3D knowledge graph"
  );
  wrap.insertBefore(renderer.domElement, labelLayer);

  const controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  controls.dampingFactor = 0.065;
  controls.minDistance = 65;
  controls.maxDistance = 1050;
  controls.autoRotate = !reducedMotionMq.matches;
  controls.autoRotateSpeed = 0.45;

  // Soft low-glare studio lighting
  scene.add(new AmbientLight(0xffffff, 0.72));
  scene.add(new HemisphereLight(0xffffff, 0x777d8c, 0.55));
  const keyLight = new DirectionalLight(0xffffff, 0.85);
  keyLight.position.set(160, 240, 190);
  scene.add(keyLight);

  // Build 3D node state (Fibonacci sphere initial layout)
  const nodes = graph.nodes.map((n, idx) => {
    const t = graph.nodes.length <= 1 ? 0 : idx / (graph.nodes.length - 1);
    const phi = Math.acos(1 - 2 * t);
    const theta = Math.PI * (1 + Math.sqrt(5)) * idx;
    const radius = centerId && n.id === centerId ? 0 : (graph.nodes.length < 30 ? 85 : 145) * (0.45 + 0.55 * Math.cbrt(t + 0.08));
    return {
      ...n,
      x: radius * Math.sin(phi) * Math.cos(theta),
      y: radius * Math.cos(phi) * 0.72,
      z: radius * Math.sin(phi) * Math.sin(theta),
      vx: 0,
      vy: 0,
      vz: 0,
    };
  });
  const nodeIndex = new Map(nodes.map((n) => [n.id, n]));
  const edges = graph.edges
    .map((e) => ({
      a: nodeIndex.get(e.src),
      b: nodeIndex.get(e.dst),
      kind: e.kind,
      phase: (e.phase || 0) % 1,
    }))
    .filter((e) => e.a && e.b);

  const adj = new Map(nodes.map((n) => [n.id, new Set()]));
  for (const e of edges) {
    adj.get(e.a.id).add(e.b.id);
    adj.get(e.b.id).add(e.a.id);
  }

  function nodeRadius(nd) {
    const base = nd.kind === "study" ? 5.6 : 4.2;
    const bonus = Math.min(5.2, Math.sqrt(nd.degree) * 1.35);
    return centerId && nd.id === centerId ? base + 3.2 : base + bonus;
  }

  // Node meshes (shared unit sphere geometry for high FPS)
  const sphereGeo = new SphereGeometry(1, 22, 16);
  const pickMeshes = [];
  for (const nd of nodes) {
    const mat = new MeshStandardMaterial({
      color: pal.groups[nd.group] || pal.groups.other,
      roughness: 0.42,
      metalness: 0.08,
      transparent: true,
      opacity: 0.96,
    });
    const mesh = new Mesh(sphereGeo, mat);
    const r = nodeRadius(nd);
    mesh.scale.setScalar(r);
    mesh.position.set(nd.x, nd.y, nd.z);
    mesh.userData.node = nd;
    nd.mesh = mesh;
    scene.add(mesh);
    pickMeshes.push(mesh);
  }

  // Subtle selection / hover halo sphere
  const haloMat = new MeshBasicMaterial({
    color: pal.halo,
    transparent: true,
    opacity: 0.24,
    wireframe: false,
    depthWrite: false,
  });
  const haloMesh = new Mesh(sphereGeo, haloMat);
  haloMesh.visible = false;
  scene.add(haloMesh);

  // 3D Edges (LineSegments with per-vertex colors)
  const edgePositions = new Float32Array(edges.length * 6);
  const edgeColors = new Float32Array(edges.length * 6);
  const edgeGeo = new BufferGeometry();
  edgeGeo.setAttribute("position", new BufferAttribute(edgePositions, 3));
  edgeGeo.setAttribute("color", new BufferAttribute(edgeColors, 3));
  const edgeMat = new LineBasicMaterial({
    vertexColors: true,
    transparent: true,
    opacity: 0.62,
  });
  const lineSegments = new LineSegments(edgeGeo, edgeMat);
  scene.add(lineSegments);

  // Animated 3D flow particles traveling along edges
  const particlePositions = new Float32Array(edges.length * 3);
  const particleGeo = new BufferGeometry();
  particleGeo.setAttribute("position", new BufferAttribute(particlePositions, 3));
  const particleMat = new PointsMaterial({
    color: pal.particle,
    size: 4.2,
    sizeAttenuation: true,
    transparent: true,
    opacity: 0.85,
  });
  const particlePoints = new Points(particleGeo, particleMat);
  scene.add(particlePoints);

  // Floating DOM labels (compositor translate3d, zero innerHTML)
  const labelEls = new Map();
  for (const nd of nodes) {
    const el = document.createElement("div");
    el.className = "graph-label";
    el.textContent = nd.label.length > 30 ? nd.label.slice(0, 28) + "…" : nd.label;
    labelLayer.appendChild(el);
    labelEls.set(nd.id, el);
  }

  let hovered = null;
  let selected = centerId ? nodeIndex.get(centerId) || null : null;
  let userPaused = reducedMotionMq.matches;
  let skippedByBrowser = false;
  let energy = 1.0;
  let rafId = 0;
  let lastTs = performance.now();
  let flyTarget = null;

  function syncHud() {
    pauseBtn.textContent = userPaused ? "Play motion" : "Pause motion";
    orbitBtn.textContent = controls.autoRotate ? "Stop orbit" : "Auto-orbit";
    orbitBtn.classList.toggle("active", controls.autoRotate && !userPaused);
  }
  syncHud();

  function stepPhysics(iterations) {
    const n = nodes.length;
    const repulse = n < 30 ? 3400 : 2100;
    const springLen = n < 30 ? 64 : 52;
    const springK = 0.028;
    const gravity = 0.009;
    const damping = 0.84;

    for (let it = 0; it < iterations; it++) {
      for (let i = 0; i < n; i++) {
        const a = nodes[i];
        for (let j = i + 1; j < n; j++) {
          const b = nodes[j];
          const dx = b.x - a.x;
          const dy = b.y - a.y;
          const dz = b.z - a.z;
          const d2 = dx * dx + dy * dy + dz * dz + 36;
          if (d2 > 180000) continue;
          const f = repulse / d2;
          const inv = 1 / Math.sqrt(d2);
          a.vx -= dx * inv * f; a.vy -= dy * inv * f; a.vz -= dz * inv * f;
          b.vx += dx * inv * f; b.vy += dy * inv * f; b.vz += dz * inv * f;
        }
      }
      for (const e of edges) {
        const dx = e.b.x - e.a.x;
        const dy = e.b.y - e.a.y;
        const dz = e.b.z - e.a.z;
        const dist = Math.sqrt(dx * dx + dy * dy + dz * dz) || 1;
        const delta = (dist - springLen) * springK;
        const fx = (dx / dist) * delta;
        const fy = (dy / dist) * delta;
        const fz = (dz / dist) * delta;
        e.a.vx += fx; e.a.vy += fy; e.a.vz += fz;
        e.b.vx -= fx; e.b.vy -= fy; e.b.vz -= fz;
      }
      let maxV = 0;
      for (const nd of nodes) {
        if (centerId && nd.id === centerId) {
          nd.x = 0; nd.y = 0; nd.z = 0;
          continue;
        }
        nd.vx = (nd.vx - nd.x * gravity) * damping;
        nd.vy = (nd.vy - nd.y * gravity) * damping;
        nd.vz = (nd.vz - nd.z * gravity) * damping;
        const sp = Math.hypot(nd.vx, nd.vy, nd.vz);
        if (sp > 14) {
          nd.vx = (nd.vx / sp) * 14;
          nd.vy = (nd.vy / sp) * 14;
          nd.vz = (nd.vz / sp) * 14;
        }
        nd.x += nd.vx; nd.y += nd.vy; nd.z += nd.vz;
        if (sp > maxV) maxV = sp;
      }
      energy = maxV;
    }
  }

  stepPhysics(userPaused ? 110 : 32);

  function syncGeometry(dt) {
    const focus = hovered || selected;
    const focusNbrs = focus ? adj.get(focus.id) : null;

    for (const nd of nodes) {
      nd.mesh.position.set(nd.x, nd.y, nd.z);
      const isFocus = nd === focus;
      const isNbr = focusNbrs && focusNbrs.has(nd.id);
      const dimmed = Boolean(focus && !isFocus && !isNbr);
      nd.mesh.material.color.setHex(pal.groups[nd.group] || pal.groups.other);
      nd.mesh.material.opacity = dimmed ? 0.22 : 0.96;
      const r = nodeRadius(nd) * (isFocus ? 1.24 : 1.0);
      nd.mesh.scale.setScalar(r);
    }

    if (focus) {
      haloMesh.visible = true;
      haloMesh.position.set(focus.x, focus.y, focus.z);
      haloMesh.scale.setScalar(nodeRadius(focus) * 1.9);
      haloMat.color.setHex(pal.halo);
    } else {
      haloMesh.visible = false;
    }

    for (let i = 0; i < edges.length; i++) {
      const e = edges[i];
      const base6 = i * 6;
      edgePositions[base6] = e.a.x;
      edgePositions[base6 + 1] = e.a.y;
      edgePositions[base6 + 2] = e.a.z;
      edgePositions[base6 + 3] = e.b.x;
      edgePositions[base6 + 4] = e.b.y;
      edgePositions[base6 + 5] = e.b.z;

      const isAdj = focus && (e.a === focus || e.b === focus);
      const c = focus
        ? (isAdj ? pal.edgeActive : pal.edgeDim)
        : (e.kind === "lineage" ? pal.edgeLineage : (e.kind === "study" ? pal.edgeStudy : pal.edgeWiki));
      edgeColors[base6] = c.r; edgeColors[base6 + 1] = c.g; edgeColors[base6 + 2] = c.b;
      edgeColors[base6 + 3] = c.r; edgeColors[base6 + 4] = c.g; edgeColors[base6 + 5] = c.b;

      if (!userPaused) {
        e.phase = (e.phase + dt * (isAdj ? 0.28 : 0.10)) % 1;
      }
      const base3 = i * 3;
      if (focus && !isAdj) {
        particlePositions[base3] = 1e6;
        particlePositions[base3 + 1] = 1e6;
        particlePositions[base3 + 2] = 1e6;
      } else {
        particlePositions[base3] = e.a.x + (e.b.x - e.a.x) * e.phase;
        particlePositions[base3 + 1] = e.a.y + (e.b.y - e.a.y) * e.phase;
        particlePositions[base3 + 2] = e.a.z + (e.b.z - e.a.z) * e.phase;
      }
    }
    edgeGeo.attributes.position.needsUpdate = true;
    edgeGeo.attributes.color.needsUpdate = true;
    particleGeo.attributes.position.needsUpdate = true;
    particlePoints.visible = !userPaused;
  }

  const projVec = new Vector3();
  function syncLabels() {
    const focus = hovered || selected;
    const focusNbrs = focus ? adj.get(focus.id) : null;
    for (const nd of nodes) {
      const el = labelEls.get(nd.id);
      const isFocus = nd === focus;
      const isNbr = focusNbrs && focusNbrs.has(nd.id);
      const show = isFocus || isNbr || nd.degree >= 6 || nodes.length <= 24;
      if (!show) {
        el.style.opacity = "0";
        continue;
      }
      projVec.set(nd.x, nd.y + nodeRadius(nd) + 3, nd.z).project(camera);
      if (projVec.z > 1 || projVec.z < -1) {
        el.style.opacity = "0";
        continue;
      }
      const sx = (projVec.x * 0.5 + 0.5) * width;
      const sy = (-projVec.y * 0.5 + 0.5) * height;
      if (sx < -40 || sx > width + 40 || sy < -20 || sy > height + 20) {
        el.style.opacity = "0";
        continue;
      }
      el.style.transform = `translate3d(${sx.toFixed(1)}px, ${sy.toFixed(1)}px, 0) translate(-50%, -100%)`;
      el.style.opacity = isFocus ? "1" : (isNbr ? "0.92" : "0.74");
      el.classList.toggle("is-focus", isFocus);
    }
  }

  const raycaster = new Raycaster();
  const pointer = new Vector2();
  let downPos = { x: 0, y: 0 };

  function pickAt(clientX, clientY) {
    const rect = renderer.domElement.getBoundingClientRect();
    pointer.x = ((clientX - rect.left) / rect.width) * 2 - 1;
    pointer.y = -((clientY - rect.top) / rect.height) * 2 + 1;
    raycaster.setFromCamera(pointer, camera);
    const hits = raycaster.intersectObjects(pickMeshes, false);
    return hits.length ? hits[0].object.userData.node : null;
  }

  renderer.domElement.addEventListener("pointermove", (ev) => {
    const hit = pickAt(ev.clientX, ev.clientY);
    if (hit !== hovered) {
      hovered = hit;
      renderer.domElement.style.cursor = hit ? "pointer" : "grab";
      if (userPaused) {
        syncGeometry(0);
        renderer.render(scene, camera);
        syncLabels();
      }
    }
  });

  renderer.domElement.addEventListener("pointerdown", (ev) => {
    downPos = { x: ev.clientX, y: ev.clientY };
    flyTarget = null;
  });

  renderer.domElement.addEventListener("pointerup", (ev) => {
    if (Math.hypot(ev.clientX - downPos.x, ev.clientY - downPos.y) > 5) return;
    const hit = pickAt(ev.clientX, ev.clientY);
    if (hit) {
      selected = hit;
      onSelect(hit);
      onActivate(hit);
      if (reducedMotionMq.matches || userPaused) {
        controls.target.set(hit.x, hit.y, hit.z);
        controls.update();
        syncGeometry(0);
        renderer.render(scene, camera);
        syncLabels();
      } else {
        flyTarget = new Vector3(hit.x, hit.y, hit.z);
      }
    }
  });

  function renderOnce(dt) {
    if (!userPaused && energy > 0.04) {
      stepPhysics(1);
    }
    if (flyTarget) {
      controls.target.lerp(flyTarget, 0.10);
      if (controls.target.distanceTo(flyTarget) < 0.8) {
        controls.target.copy(flyTarget);
        flyTarget = null;
      }
    }
    controls.autoRotate = !userPaused && autoOrbitEnabled;
    controls.update();
    syncGeometry(dt);
    renderer.render(scene, camera);
    syncLabels();
  }

  let autoOrbitEnabled = !reducedMotionMq.matches;
  syncHud();

  function tick(now) {
    rafId = 0;
    if (skippedByBrowser) return;
    const dt = Math.min(0.05, (now - lastTs) / 1000);
    lastTs = now;
    renderOnce(dt);
    if (!userPaused) {
      rafId = requestAnimationFrame(tick);
    }
  }

  function kick() {
    if (skippedByBrowser) return;
    if (!rafId) {
      lastTs = performance.now();
      rafId = requestAnimationFrame(tick);
    }
  }

  controls.addEventListener("change", () => {
    if (userPaused) {
      renderer.render(scene, camera);
      syncLabels();
    }
  });

  pauseBtn.addEventListener("click", () => {
    userPaused = !userPaused;
    syncHud();
    if (userPaused) {
      if (rafId) { cancelAnimationFrame(rafId); rafId = 0; }
      renderOnce(0);
    } else {
      energy = Math.max(energy, 0.25);
      kick();
    }
  });

  orbitBtn.addEventListener("click", () => {
    autoOrbitEnabled = !autoOrbitEnabled;
    controls.autoRotate = !userPaused && autoOrbitEnabled;
    syncHud();
    if (!userPaused) kick();
  });

  resetBtn.addEventListener("click", () => {
    flyTarget = null;
    controls.target.set(0, 0, 0);
    camera.position.set(0, initialDist * 0.28, initialDist);
    controls.update();
    renderOnce(0);
  });

  const onThemeChange = () => {
    pal = currentPalette();
    scene.background = new Color(pal.bg);
    scene.fog = new FogExp2(pal.bg, pal.fogDensity);
    particleMat.color.setHex(pal.particle);
    haloMat.color.setHex(pal.halo);
    renderOnce(0);
  };
  window.addEventListener("atlas-theme-change", onThemeChange);

  wrap.addEventListener("contentvisibilityautostatechange", (ev) => {
    skippedByBrowser = Boolean(ev.skipped);
    if (skippedByBrowser && rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    } else if (!skippedByBrowser && !userPaused) {
      kick();
    }
  });

  let io = null;
  if (!("contentVisibility" in document.documentElement.style) && "IntersectionObserver" in window) {
    io = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        skippedByBrowser = !entry.isIntersecting;
        if (skippedByBrowser && rafId) { cancelAnimationFrame(rafId); rafId = 0; }
        else if (!skippedByBrowser && !userPaused) kick();
      }
    }, { rootMargin: "200px" });
    io.observe(wrap);
  }

  const ro = "ResizeObserver" in window
    ? new ResizeObserver(() => {
        width = Math.max(320, wrap.clientWidth || 720);
        camera.aspect = width / height;
        camera.updateProjectionMatrix();
        renderer.setSize(width, height);
        renderOnce(0);
      })
    : null;
  if (ro) ro.observe(wrap);

  renderOnce(0);
  if (!userPaused) kick();

  return {
    destroy() {
      if (rafId) cancelAnimationFrame(rafId);
      if (io) io.disconnect();
      if (ro) ro.disconnect();
      window.removeEventListener("atlas-theme-change", onThemeChange);
      controls.dispose();
      sphereGeo.dispose();
      edgeGeo.dispose();
      particleGeo.dispose();
      edgeMat.dispose();
      particleMat.dispose();
      haloMat.dispose();
      for (const nd of nodes) nd.mesh.material.dispose();
      renderer.dispose();
    },
    redraw() { renderOnce(0); },
  };
}

window.VioletAtlasGraph3D = { mountGraph3D, supportsWebGL };
