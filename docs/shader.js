(() => {
  const host = document.getElementById("hero-glow");
  const canvas = document.getElementById("glow");
  if (!host || !canvas) return;

  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");

  // Статичный градиент: WebGL недоступен или анимация не нужна.
  function fallback() {
    host.classList.add("is-static");
  }

  if (reduced.matches) {
    fallback();
    return;
  }

  const gl = canvas.getContext("webgl", {
    alpha: false,
    antialias: false,
    depth: false,
    stencil: false,
    powerPreference: "low-power",
  });

  if (!gl) {
    fallback();
    return;
  }

  const VERT = "attribute vec2 a_pos; void main(){ gl_Position = vec4(a_pos, 0.0, 1.0); }";

  const FRAG = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif

uniform vec2 u_res;
uniform float u_time;
uniform vec2 u_mouse;
uniform float u_dark;

float hash(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  float a = hash(i);
  float b = hash(i + vec2(1.0, 0.0));
  float c = hash(i + vec2(0.0, 1.0));
  float d = hash(i + vec2(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float fbm(vec2 p) {
  float value = 0.0;
  float amplitude = 0.5;
  for (int i = 0; i < 4; i++) {
    value += amplitude * noise(p);
    p *= 2.02;
    amplitude *= 0.5;
  }
  return value;
}

void main() {
  vec2 uv = gl_FragCoord.xy / u_res.xy;
  vec2 p = uv;
  p.x *= u_res.x / u_res.y;

  float t = u_time * 0.04;
  vec2 shift = (u_mouse - 0.5) * 0.06;

  float n1 = fbm(p * 2.2 + vec2(t * 0.6, -t * 0.45) + shift);
  float n2 = fbm(p * 3.1 - vec2(t * 0.4, t * 0.3) - shift * 1.6);
  float k = smoothstep(0.22, 0.86, n1 * 0.65 + n2 * 0.35);

  vec3 base = mix(vec3(0.980, 0.980, 0.976), vec3(0.043, 0.043, 0.047), u_dark);
  vec3 peach = mix(vec3(0.973, 0.918, 0.855), vec3(0.106, 0.078, 0.058), u_dark);
  vec3 sand = mix(vec3(0.960, 0.929, 0.898), vec3(0.086, 0.075, 0.067), u_dark);

  vec3 col = mix(base, peach, k);
  col = mix(col, sand, smoothstep(0.55, 1.0, n2) * 0.55);

  float grain = hash(gl_FragCoord.xy + fract(u_time) * 57.0) - 0.5;
  col += grain * 0.014;

  gl_FragColor = vec4(col, 1.0);
}
`;

  function compile(type, source) {
    const shader = gl.createShader(type);
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      gl.deleteShader(shader);
      return null;
    }
    return shader;
  }

  const vs = compile(gl.VERTEX_SHADER, VERT);
  const fs = compile(gl.FRAGMENT_SHADER, FRAG);
  if (!vs || !fs) {
    fallback();
    return;
  }

  const program = gl.createProgram();
  gl.attachShader(program, vs);
  gl.attachShader(program, fs);
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    fallback();
    return;
  }
  gl.useProgram(program);

  const buffer = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const aPos = gl.getAttribLocation(program, "a_pos");
  gl.enableVertexAttribArray(aPos);
  gl.vertexAttribPointer(aPos, 2, gl.FLOAT, false, 0, 0);

  const uRes = gl.getUniformLocation(program, "u_res");
  const uTime = gl.getUniformLocation(program, "u_time");
  const uMouse = gl.getUniformLocation(program, "u_mouse");
  const uDark = gl.getUniformLocation(program, "u_dark");

  const SCALE = 0.6;
  const pointer = { x: 0.5, y: 0.5 };
  const smoothed = { x: 0.5, y: 0.5 };

  let frame = 0;
  let running = false;
  let start = performance.now();
  let elapsedBase = 0;

  function isDark() {
    const explicit = document.documentElement.dataset.theme;
    if (explicit === "dark") return 1;
    if (explicit === "light") return 0;
    return window.matchMedia("(prefers-color-scheme: dark)").matches ? 1 : 0;
  }

  function resize() {
    const rect = host.getBoundingClientRect();
    const width = Math.max(1, Math.round(rect.width * SCALE));
    const height = Math.max(1, Math.round(rect.height * SCALE));
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
      gl.viewport(0, 0, width, height);
    }
    gl.uniform2f(uRes, width, height);
  }

  function draw(now) {
    const elapsed = elapsedBase + (now - start) / 1000;
    smoothed.x += (pointer.x - smoothed.x) * 0.05;
    smoothed.y += (pointer.y - smoothed.y) * 0.05;
    gl.uniform1f(uTime, elapsed);
    gl.uniform2f(uMouse, smoothed.x, 1 - smoothed.y);
    gl.uniform1f(uDark, isDark());
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  function loop(now) {
    if (!running) return;
    draw(now);
    frame = requestAnimationFrame(loop);
  }

  function play() {
    if (running) return;
    running = true;
    start = performance.now();
    frame = requestAnimationFrame(loop);
  }

  function stop() {
    if (!running) return;
    elapsedBase += (performance.now() - start) / 1000;
    running = false;
    cancelAnimationFrame(frame);
  }

  window.addEventListener(
    "pointermove",
    (event) => {
      pointer.x = event.clientX / window.innerWidth;
      pointer.y = event.clientY / window.innerHeight;
    },
    { passive: true }
  );

  window.addEventListener("resize", () => {
    resize();
    if (!running) draw(performance.now());
  });

  document.addEventListener("visibilitychange", () => {
    if (document.hidden) stop();
    else if (visible) play();
  });

  let visible = true;
  if ("IntersectionObserver" in window) {
    const observer = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          visible = entry.isIntersecting;
          if (visible && !document.hidden) play();
          else stop();
        });
      },
      { threshold: 0 }
    );
    observer.observe(host);
  }

  reduced.addEventListener("change", () => {
    if (reduced.matches) {
      stop();
      fallback();
    }
  });

  new MutationObserver(() => {
    if (!running) draw(performance.now());
  }).observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });

  // Инициализация после первой отрисовки, чтобы не задерживать LCP.
  const deferred = window.requestIdleCallback || ((fn) => setTimeout(fn, 200));
  deferred(() => {
    resize();
    play();
  });
})();
