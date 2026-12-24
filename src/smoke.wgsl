struct V { @builtin(position) p: vec4f, @location(0) c: vec3f }
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
  let a = array(vec2f(0.0, 0.7), vec2f(-0.7, -0.6), vec2f(0.7, -0.6));
  let c = array(vec3f(1.0, 0.4, 0.2), vec3f(0.2, 0.8, 0.5), vec3f(0.2, 0.5, 1.0));
  return V(vec4f(a[i], 0.0, 1.0), c[i]);
}
@fragment fn fs(v: V) -> @location(0) vec4f { return vec4f(v.c, 1.0); }
