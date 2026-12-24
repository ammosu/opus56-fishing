struct P { a: vec4f };
@group(1) @binding(0) var hdr: texture_2d<f32>;
@group(1) @binding(1) var dep: texture_depth_2d;
@group(1) @binding(2) var aux: texture_2d<f32>;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V { let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return V(vec4f(q * 2.0 - 1.0, 0.0, 1.0), vec2f(q.x, 1.0 - q.y)); }
fn dir_at(uv: vec2f) -> vec3f { let h = G.ivp * vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0); return normalize(h.xyz / h.w - G.cam.xyz); }
@fragment fn fs_sky(i: V) -> Out {
  let d = dir_at(i.uv); var c: vec3f;
  if (G.flags.x > 0.5) { // 水下的背景：遠處濁水
c = water_ins(d, select(fog_depth(d.y, 60.0), max(-d.y * 0.9, 0.05), G.flags.y > 0.5));
  } else { sky_j = bayer(floor(i.pos.xy) + 5.588238 * G.flags.w); c = sky(d, 1.0); if (d.y < 0.12) { c = mix(c, fog_above(c, G.cam.xyz + d * 160.0), smoothstep(0.12, 0.0, d.y)); } }
  let ndc = vec4f(i.uv.x * 2.0 - 1.0, 1.0 - i.uv.y * 2.0, 0.0, 1.0); return Out(vec4f(c, select(0.0, 2000.0, G.flags.y > 0.5)), motion(ndc, G.pvp * vec4f(G.cam.xyz + d * 2000.0, 1.0)), vec4f(0.5, 0.5, 1.0, 0.0));
}
// 水面以上的霧與光束：讀深度，每個像素只算一次
@fragment fn fs_fog(i: V) -> Out {
  let z = textureLoad(dep, vec2i(i.pos.xy), 0); if (z <= 0.0 || G.flags.x > 0.5) { discard; }
  let h = G.ivp * vec4f(i.uv.x * 2.0 - 1.0, 1.0 - i.uv.y * 2.0, z, 1.0); let p = h.xyz / h.w; if (p.y < 0.0) { discard; }
  return Out(fog_of(p), vec2f(0.0), vec4f(0.0));
}
@fragment fn fs_skymap(i: V) -> @location(0) vec4f { let a = (i.uv.x - 0.5) * 6.2831853; let y = i.uv.y * i.uv.y; let r = sqrt(max(1.0 - y * y, 0.0)); return vec4f(sky(vec3f(sin(a) * r, y, -cos(a) * r), 0.0), 1.0); }
fn tone(x: vec3f) -> vec3f { // AgX 風格的簡化曲線：高光柔、暗部不死黑
  let m = mat3x3f(vec3f(0.842, 0.0423, 0.0424), vec3f(0.0784, 0.8786, 0.0784), vec3f(0.0792, 0.0791, 0.8791));
  let im = mat3x3f(vec3f(1.1968, -0.0528, -0.0529), vec3f(-0.0980, 1.1519, -0.0980), vec3f(-0.0990, -0.0989, 1.1511));
  var v = m * max(x, vec3f(1e-6)); v = clamp((log2(v) + 12.47393) / 16.5, vec3f(0.0), vec3f(1.0));
  let v2 = v * v; let v4 = v2 * v2; v = 15.5 * v4 * v2 - 40.14 * v4 * v + 31.96 * v4 - 6.868 * v2 * v + 0.4298 * v2 + 0.1191 * v - 0.00232;
  let lum = dot(v, vec3f(0.2126, 0.7152, 0.0722)); v = pow(max(v, vec3f(0.0)), vec3f(1.30)); v = lum + (v - lum) * select(mix(0.72, 1.16, smoothstep(0.04, 0.50, lum)), 1.16, G.flags.x > 0.5); v = clamp(v, vec3f(0.0), vec3f(1.0));
  // 對比曲線：以中間調為軸，暗部往下、亮部往上；水下本來就對得上參考，只輕輕帶過
  let g = select(1.24, 1.06, G.flags.x > 0.5); let pv = 0.40; v = select(1.0 - (1.0 - pv) * pow((1.0 - v) / (1.0 - pv), vec3f(g + 0.10)), pv * pow(v / pv, vec3f(g)), v < vec3f(pv));
  return pow(max(im * v, vec3f(0.0)), vec3f(2.2));
}
fn sq(c: vec3f) -> vec3f { return c / (1.0 + max(c.r, max(c.g, c.b))); }
@fragment fn fs_final(i: V) -> @location(0) vec4f {
  // 輕微銳化補回反鋸齒的柔化，限制在鄰居範圍內才不會有白邊。先壓縮再銳化：在線性值上做，強光水面旁的邊緣像素會被推回最暗的鄰居，竿緣就成了鋸齒
  let e = G.screen.zw; var c = sq(textureSampleLevel(hdr, smp_clamp, i.uv, 0.0).rgb); let n0 = sq(textureSampleLevel(hdr, smp_clamp, i.uv + vec2f(e.x, 0.0), 0.0).rgb); let n1 = sq(textureSampleLevel(hdr, smp_clamp, i.uv - vec2f(e.x, 0.0), 0.0).rgb); let n2 = sq(textureSampleLevel(hdr, smp_clamp, i.uv + vec2f(0.0, e.y), 0.0).rgb); let n3 = sq(textureSampleLevel(hdr, smp_clamp, i.uv - vec2f(0.0, e.y), 0.0).rgb);
  c = clamp(c + (c - (n0 + n1 + n2 + n3) * 0.25) * 0.35, min(c, min(min(n0, n1), min(n2, n3))), max(c, max(max(n0, n1), max(n2, n3)))); c = c / max(1.0 - max(c.r, max(c.g, c.b)), 0.002);
  // 泛光：六層模糊平均後混進一點，太陽與水面閃光才會暈開
  c = mix(c, textureSampleLevel(aux, smp_clamp, i.uv, 0.0).rgb / 6.0, select(0.040, 0.10, G.flags.x > 0.5));
  let x = -1.25 - textureLoad(hdr, vec2i(0), 0).a; let dk = smoothstep(0.9, 2.4, x); // 亮景略收、暗景多放一點
  let ev = clamp(select(x * mix(0.74, 0.80, dk) - mix(0.50, 0.40, dk), x * 0.66 - 0.14, G.flags.x > 0.5), -1.35, 1.9); c *= G.lens.z * exp2(ev);
  let q = i.uv - 0.5; c *= 1.0 - dot(q, q) * 0.55; c = tone(c);
  let g = hash21(i.pos.xy + fract(G.cam.w) * 917.0) - 0.5; c += g * 0.012 * (0.3 + sqrt(max(c, vec3f(0.0))));
  return vec4f(max(c, vec3f(0.0)), 1.0);
}
