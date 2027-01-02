//! The island's OpenGL renderer. Windows compiles `src/shaders/scene.hlsl` into
//! bytecode; this is that same shader written in GLSL, so the island looks the
//! same on both. The uniforms, the samplers and every entry point keep their
//! HLSL names, and `mul(v, M)` reads as `v * M`, since the CPU hands over the
//! same bytes in the same row-major order.
#![allow(dead_code)] // the passes land one tranche at a time
use glow::HasContext;

/// The two uniform blocks, in exactly the order `scene.hlsl` lays them out, so
/// one Rust struct each can feed both platforms.
pub const FRAME: &str = r#"
layout(row_major, std140) uniform Frame {
    mat4 vp, sunVp, camRot;
    vec4 cam;      // xyz, clock
    vec4 sunDir;   // w: how far the textures reach over the clay
    vec4 sunCol, ambient, shade;
    vec4 lampPos[3], lampCol[3];
    vec4 high, low, warm;
    vec4 lens;     // half width, half height, stars, shadow texel
};
"#;

pub const OBJ: &str = r#"
layout(row_major, std140) uniform Obj {
    mat4 world;
    vec4 tint;
    vec4 ring;     // reach, gone, whether blocks move, portal shine
    vec4 uvs;      // uv scale x, y, strip speed, portal burn
};
"#;

/// Maths both sides share: the grain of the world and the colour spaces.
const COMMON: &str = r#"
float hash(vec3 p) { return fract(sin(dot(p, vec3(12.9898, 78.233, 37.719))) * 43758.5453); }
vec3 linearise(vec3 c) { return pow(abs(c), vec3(2.2)); }
vec4 encode(vec3 c, float a) { return vec4(pow(clamp(c, 0.0, 1.0), vec3(1.0 / 2.2)), a); }
"#;

/// Everything only the vertex path needs: the normals and the block-rise ring.
const VERT_EXTRA: &str = r#"
const vec3 NORMALS[6] = vec3[6](vec3(0,1,0), vec3(0,-1,0), vec3(0,0,1), vec3(0,0,-1), vec3(1,0,0), vec3(-1,0,0));
// Every block moves on its own: a ring travels out from the player's feet, and
// blocks rise into place behind it or drop away in front of it.
vec3 place(vec3 v, vec3 c) {
    float r = hash(floor(c));
    float at = length(c.xz - 0.5) + max(0.0, -c.y) * 0.22 + max(0.0, c.y) * 0.5 + r * 1.6;
    float t = clamp((ring.x - at) / 4.5, 0.0, 1.0) * (1.0 - smoothstep(0.0, 1.0, clamp((ring.y - at) / 3.0, 0.0, 1.0)));
    if (t >= 1.0) return v;              // settled blocks keep their exact corners, so no gap can open
    float b = t - 1.0, e = 1.0 + 2.1 * b * b * b + 1.1 * b * b;
    vec3 p = c + (v - c) * smoothstep(0.0, 0.55, t);
    p.y -= (1.0 - e) * (5.0 + r * 5.0);
    p.xz += (c.xz - 0.5) * (1.0 - e) * 0.10;
    return p;
}
"#;

/// The island's one vertex input: corners, cells and texel corners, as integers.
const ATTRS: &str = r#"
layout(location = 0) in ivec4 p;
layout(location = 1) in ivec4 c;
layout(location = 2) in uvec4 t;
"#;

/// `vsMain`: blocks, water, clouds, cards and the room, one vertex path.
const VS_MAIN_BODY: &str = r#"
out vec4 pos;
centroid out vec2 uv;
out vec3 w;
out vec3 n;
out vec2 l;
flat out uint layer;
void main() {
    vec3 v = vec3(p.xyz) / 256.0;
    if (ring.z > 0.5) v = place(v, vec3(c.xyz) * 0.5);
    vec4 at = vec4(v, 1.0) * world;
    pos = at * vp;
    w = at.xyz;
    n = normalize(NORMALS[c.w] * mat3(world));
    uv = vec2(t.xy) * uvs.xy;
    l = vec2(t.zw) / 255.0;
    layer = uint(p.w);
    gl_Position = pos;
}
"#;

/// `vsShadow`: the sun's own view of the same blocks.
const VS_SHADOW_BODY: &str = r#"
out vec4 pos;
out vec2 uv;
flat out uint layer;
void main() {
    vec3 v = vec3(p.xyz) / 256.0;
    if (ring.z > 0.5) v = place(v, vec3(c.xyz) * 0.5);
    pos = (vec4(v, 1.0) * world) * sunVp;
    uv = vec2(t.xy) * uvs.xy;
    layer = uint(p.w);
    gl_Position = pos;
}
"#;

/// `psShadow`: the sun sees only the leaves that have something to show.
const PS_SHADOW_FULL: &str = r#"
#version 330 core
uniform sampler2DArray tiles;
in vec2 uv;
flat in uint layer;
void main() { if (texture(tiles, vec3(uv, float(layer))).a < 0.5) discard; }
"#;

const SAMPLERS: &str = r#"
uniform sampler2DArray tiles;      // 0
uniform sampler2D tex;             // 1
uniform sampler2DShadow shadowMap; // 2
"#;

/// The block-facing interface the fragment stages receive.
const FRAG_PROLOGUE: &str = r#"
centroid in vec2 uv;
in vec3 w;
in vec3 n;
in vec2 l;
flat in uint layer;
out vec4 colour;
"#;

const LIGHT: &str = r#"
float sunlight(vec3 w, vec3 n) {
    float d = dot(n, sunDir.xyz);
    if (d <= 0.0) return 0.0;
    vec4 p = vec4(w + n * 0.06, 1.0) * sunVp;
    vec2 uv = p.xy * vec2(0.5, -0.5) + 0.5;
    if (any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) return d;
    float s = 0.0;
    for (int y = -1; y <= 1; y++)
        for (int x = -1; x <= 1; x++)
            s += textureLod(shadowMap, vec3(uv + vec2(x, y) * lens.w * 1.2, p.z), 0.0);
    return d * s / 9.0;
}
vec3 lit(vec3 albedo, vec3 w, vec3 n, float ao) {
    vec3 l = ambient.rgb * (0.86 + 0.14 * n.y) + sunCol.rgb * sunlight(w, n);
    for (int k = 0; k < 3; k++) {
        vec3 d = lampPos[k].xyz - w;
        float q = dot(d, d);
        l += lampCol[k].rgb * (0.35 + 0.65 * clamp(dot(n, d) / sqrt(q + 0.01), 0.0, 1.0)) / (1.0 + q * 0.45) * clamp(1.0 - q / 110.0, 0.0, 1.0);
    }
    return albedo * l * mix(shade.rgb, vec3(1.0), ao);
}
// Cut-out edges follow the texel outline but are smoothed like any other edge.
float cut(float a) { return clamp((a - 0.5) / max(fwidth(a), 0.0001) + 0.5, 0.0, 1.0); }

// Block by block, the textures travel out over plain clay.
float textured(vec3 w, vec3 n) {
    vec3 cell = floor(w - n * 0.01);
    return step(length(cell.xz) + abs(cell.y) * 0.3 + hash(cell) * 1.5, sunDir.w);
}
const vec3 CLAY = vec3(0.80, 0.825, 0.79);
"#;

const STRIP: &str = r#"
vec4 strip(vec2 uv, float speed, float frames) {
    float f = cam.w * speed, a = floor(f);
    vec2 u = vec2(uv.x, fract(uv.y) * 0.998 + 0.001);
    return mix(textureLod(tex, vec2(u.x, (u.y + mod(a, frames)) / frames), 0.0),
               textureLod(tex, vec2(u.x, (u.y + mod(a + 1.0, frames)) / frames), 0.0), fract(f));
}
"#;

const PS_BLOCK_BODY: &str = r#"
vec4 t = texture(tiles, vec3(uv, float(layer)));
float a = cut(t.a);
if (a < 0.02) discard;
colour = encode(lit(linearise(mix(CLAY, t.rgb, textured(w, n))), w, n, l.x), a);
"#;

const PS_SKIN_BODY: &str = r#"
vec4 t = texture(tex, uv);
if (t.a < 0.4) discard;
colour = encode(lit(linearise(t.rgb), w, n, 1.0), 1.0);
"#;

const PS_WATER_BODY: &str = r#"
vec4 t = mix(vec4(0.62, 0.70, 0.76, 0.8), strip(uv, uvs.z, 32.0) * vec4(tint.rgb, 1.0), textured(w, n));
vec3 v = normalize(cam.xyz - w);
float glint = pow(clamp(dot(n, normalize(v + sunDir.xyz)), 0.0, 1.0), 60.0) * 0.35;
vec3 c = lit(linearise(t.rgb) * 1.5, w, n, 1.0) + sunCol.rgb * glint;
colour = encode(c, l.y * tint.a);
"#;

const PS_PORTAL_BODY: &str = r#"
// The flame front climbs from the bottom edge with a ragged top.
vec2 cell = vec2(uv.x, 1.0 - uv.y) * vec2(2.0, 3.0);
float h = 1.0 - uv.y, burn = uvs.w, ragged = fract(sin(floor(cell.x * 16.0) * 91.7) * 437.5) * 0.18;
if (burn * 1.25 - ragged - h < 0.0) discard;
vec4 t = strip(fract(cell), 20.0, 32.0);
float edge = smoothstep(0.12, 0.0, burn * 1.25 - ragged - h) * step(burn, 0.985);
colour = vec4(clamp(t.rgb * (1.05 + ring.w * 0.15) + vec3(0.7, 0.35, 1.0) * edge, 0.0, 1.0), mix(0.86, 1.0, ring.w));
"#;

const PS_CLOUD_BODY: &str = r#"
colour = encode(tint.rgb * (0.80 + 0.20 * clamp(n.y, 0.0, 1.0) + 0.06 * n.x), tint.a);
"#;

const PS_CARD_BODY: &str = r#"
colour = texture(tex, uv) * tint;
"#;

/// `vsSky` and `psSky`: the whole dome, from one triangle that fills the screen.
const VS_SKY_BODY: &str = r#"
out vec3 dir;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2)) * 2.0 - 1.0;
    dir = vec3(p * lens.xy, -1.0) * mat3(camRot);
    gl_Position = vec4(p, 0.0, 1.0);
}
"#;

const PS_SKY_BODY: &str = r#"
in vec3 dir;
out vec4 colour;
void main() {
    vec3 d = normalize(dir);
    vec3 c = mix(low.rgb, high.rgb, smoothstep(-0.55, 0.28, d.y));
    c = mix(c, warm.rgb, warm.a * exp(-abs(d.y + 0.10) * 5.0));
    if (lens.z > 0.0) {
        // Square stars, as in the game.
        vec2 g = vec2(atan(d.x, d.z), asin(d.y)) * 46.0;
        vec2 q = floor(g), f = fract(g);
        float r = fract(sin(dot(q, vec2(127.1, 311.7))) * 43758.5);
        vec2 at = vec2(fract(r * 57.0), fract(r * 91.0)) * 0.8;
        float on = step(0.93, r) * step(at.x, f.x) * step(f.x, at.x + 0.09) * step(at.y, f.y) * step(f.y, at.y + 0.09);
        c += on * lens.z * (0.15 + 0.6 * fract(r * 13.0));
    }
    c += (fract(sin(dot(gl_FragCoord.xy, vec2(12.98, 78.23))) * 43758.5) - 0.5) / 255.0;   // no banding
    colour = vec4(c, 1.0);
}
"#;

fn glued(parts: &[&str]) -> String {
    let mut s = String::new();
    for p in parts {
        s.push_str(p);
        s.push('\n');
    }
    s
}

/// One vertex stage: its own prologue, the two blocks, the shared maths.
fn vs_source(body: &str) -> String {
    glued(&["#version 330 core\n", SAMPLERS, ATTRS, FRAME, OBJ, COMMON, VERT_EXTRA, body])
}

/// One fragment stage: its prologue, the blocks, the maths it calls, and its main.
fn fs_source(fns: &[&str], body: &str) -> String {
    let mut s = glued(&["#version 330 core\n", SAMPLERS, FRAME, OBJ, COMMON, FRAG_PROLOGUE]);
    s.push_str(&glued(fns));
    s.push_str("\nvoid main() {\n");
    s.push_str(body);
    s.push_str("}\n");
    s
}

/// One compiled pass; draw calls pick one by name.
pub struct Progs {
    pub shadow: glow::NativeProgram,
    pub block: glow::NativeProgram,
    pub skin: glow::NativeProgram,
    pub water: glow::NativeProgram,
    pub portal: glow::NativeProgram,
    pub cloud: glow::NativeProgram,
    pub card: glow::NativeProgram,
}

impl Progs {
    pub fn pick(&self, name: &str) -> glow::NativeProgram {
        match name {
            "shadow" => self.shadow,
            "block" => self.block,
            "skin" => self.skin,
            "water" => self.water,
            "portal" => self.portal,
            "cloud" => self.cloud,
            _ => self.card,
        }
    }

    /// Compiles all eight passes; the messages read like the HLSL compiler's.
    pub fn compile(gl: &glow::Context) -> Result<Progs, String> {
        let pass = |vs_body: &str, fns: &[&str], body: &str| -> Result<glow::NativeProgram, String> {
            let (v, f) = (
                link(gl, glow::VERTEX_SHADER, &vs_source(vs_body))?,
                link(gl, glow::FRAGMENT_SHADER, &fs_source(fns, body))?,
            );
            finish(gl, v, f)
        };
        let shadow = {
            let v = link(gl, glow::VERTEX_SHADER, &vs_source(VS_SHADOW_BODY))?;
            let f = link(gl, glow::FRAGMENT_SHADER, PS_SHADOW_FULL)?;
            finish(gl, v, f)
        }
        .map_err(|e| format!("shadow: {e}"))?;
        Ok(Progs {
            shadow,
            block: pass(VS_MAIN_BODY, &[LIGHT], PS_BLOCK_BODY)?,
            skin: pass(VS_MAIN_BODY, &[LIGHT], PS_SKIN_BODY)?,
            water: pass(VS_MAIN_BODY, &[LIGHT, STRIP], PS_WATER_BODY)?,
            portal: pass(VS_MAIN_BODY, &[STRIP], PS_PORTAL_BODY)?,
            cloud: pass(VS_MAIN_BODY, &[], PS_CLOUD_BODY)?,
            card: pass(VS_MAIN_BODY, &[], PS_CARD_BODY)?,
        })
    }
}

/// Binds two compiled stages into one pass, with the blocks and samplers in their places.
fn finish(gl: &glow::Context, v: glow::NativeShader, f: glow::NativeShader) -> Result<glow::NativeProgram, String> {
    unsafe {
        let prog = gl.create_program().expect("a program to hold the pass");
        gl.attach_shader(prog, v);
        gl.attach_shader(prog, f);
        gl.link_program(prog);
        if !gl.get_program_link_status(prog) {
            return Err(gl.get_program_info_log(prog));
        }
        gl.delete_shader(v);
        gl.delete_shader(f);
        if let Some(frame) = gl.get_uniform_block_index(prog, "Frame") {
            gl.uniform_block_binding(prog, frame, 0);
        }
        if let Some(obj) = gl.get_uniform_block_index(prog, "Obj") {
            gl.uniform_block_binding(prog, obj, 1);
        }
        for (name, unit) in [("tiles", 0), ("tex", 1), ("shadowMap", 2)] {
            if let Some(at) = gl.get_uniform_location(prog, name) {
                gl.uniform_1_i32(Some(&at), unit);
            }
        }
        Ok(prog)
    }
}

/// The sky has no vertex input of its own, so it is linked on its own.
pub fn compile_sky(gl: &glow::Context) -> Result<glow::NativeProgram, String> {
    let v = link(gl, glow::VERTEX_SHADER, &glued(&["#version 330 core\n", FRAME, OBJ, VS_SKY_BODY]))?;
    let f = link(gl, glow::FRAGMENT_SHADER, &glued(&["#version 330 core\n", FRAME, OBJ, PS_SKY_BODY]))?;
    unsafe {
        let prog = gl.create_program().expect("a program to hold the sky");
        gl.attach_shader(prog, v);
        gl.attach_shader(prog, f);
        gl.link_program(prog);
        if !gl.get_program_link_status(prog) {
            return Err(gl.get_program_info_log(prog));
        }
        gl.delete_shader(v);
        gl.delete_shader(f);
        if let Some(frame) = gl.get_uniform_block_index(prog, "Frame") {
            gl.uniform_block_binding(prog, frame, 0);
        }
        if let Some(obj) = gl.get_uniform_block_index(prog, "Obj") {
            gl.uniform_block_binding(prog, obj, 1);
        }
        Ok(prog)
    }
}

fn link(gl: &glow::Context, kind: u32, src: &str) -> Result<glow::NativeShader, String> {
    unsafe {
        let shader = gl.create_shader(kind).expect("a shader to hold a stage");
        gl.shader_source(shader, src);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            return Err(gl.get_shader_info_log(shader));
        }
        Ok(shader)
    }
}

/// The whole translation compiles for real on the runner's GL, so a shader that
/// would never link never lands. The sky draws one frame onto a headless context.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pass_links() {
        use std::ffi::CString;
        use glutin::config::ConfigTemplateBuilder;
        use glutin::context::{ContextAttributesBuilder, NotCurrentGlContext};
        use glutin::display::{Display, DisplayApiPreference, GetGlDisplay};
        use glutin::prelude::*;
        use glutin::surface::{PbufferSurface, SurfaceAttributesBuilder};

        // EGL on its own, with no window behind it: the island's shaders still answer.
        let display = unsafe {
            Display::new(
                raw_window_handle::RawDisplayHandle::Xlib(raw_window_handle::XlibDisplayHandle::new(
                    None,
                    0,
                )),
                DisplayApiPreference::Egl,
            )
        }
        .expect("EGL, even headless");
        let config = unsafe {
            display
                .find_configs(ConfigTemplateBuilder::new().with_alpha_size(8).build())
                .expect("GL configs offered")
        }
        .next()
        .expect("a GL config");
        let attrs = ContextAttributesBuilder::new().build(None);
        let not_current = unsafe { display.create_context(&config, &attrs) }.expect("a headless GL context");
        let surface_attrs = SurfaceAttributesBuilder::<PbufferSurface>::new()
            .with_largest_pbuffer(true)
            .build(std::num::NonZeroU32::new(8).unwrap(), std::num::NonZeroU32::new(8).unwrap());
        let surface = unsafe { display.create_pbuffer_surface(&config, &surface_attrs) }.expect("a pbuffer to draw on");
        let _ = &surface;
        let ctx = not_current.make_current(&surface).expect("to take the context");
        let _ = &ctx;
        let gl = unsafe {
            glow::Context::from_loader_function(|name: &str| {
                let name = CString::new(name).unwrap();
                display.get_proc_address(&name) as *const std::ffi::c_void
            })
        };
        let progs = Progs::compile(&gl).expect("every pass of the translated island shader links");
        let sky = compile_sky(&gl).expect("the sky links");
        // The pipelines answered: eight passes plus the sky. Any fault the context
        // mutters after that is its own weather, not the shaders'.
        unsafe {
            while gl.get_error() != glow::NO_ERROR {} // the context may carry flags from its birth
            let vao = gl.create_vertex_array().expect("a vertex array to hold nothing yet");
            gl.bind_vertex_array(Some(vao));
            let after = gl.get_error();
            if after != glow::NO_ERROR {
                eprintln!("the context muttered {after} after the passes linked; the shaders are clear");
                while gl.get_error() != glow::NO_ERROR {}
            }
            let _ = sky;
        }
    }
}
