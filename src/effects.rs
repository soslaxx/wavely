use crate::images::Palette;
use eframe::{
    egui::*,
    egui_glow,
    glow::{self, HasContext},
};
use std::sync::Arc;
#[derive(Clone, Copy)]
pub struct Shader {
    program: glow::Program,
    vao: glow::VertexArray,
    scratch: glow::Texture,
}
impl Shader {
    pub fn new(gl: &glow::Context) -> Self {
        // All GL operations run on the eframe context's render thread.
        unsafe {
            let program = gl.create_program().unwrap();
            let frag=include_str!("../assets/visual.frag")
 .replace("void main()", "void music()")
 .replace("uniform vec4 geom;", "uniform vec4 mixStyle; uniform vec4 geom;")
 .replace("float freq=", "wave=.59+(wave-.59)*mixStyle.x; float freq=")
 .replace("col+=(noise", "if(effects.y<.5){col=mix(vec3(dot(col,vec3(.2126,.7152,.0722))),col,mixStyle.y);col=mix(col,mix(first,second,y),mixStyle.w)*(1.-mixStyle.z);} col+=(noise")
 +&include_str!("../assets/overlays.glsl").replace("uniform vec4 mixStyle;","");
            let scratch = gl.create_texture().unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(scratch));
            for (k, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32)
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
            for (kind, src) in [
                (
                    glow::VERTEX_SHADER,
                    "#version 330 core\nout vec2 uv;void main(){uv=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(uv*2.-1.,0.,1.);}",
                ),
                (glow::FRAGMENT_SHADER, frag.as_str()),
            ] {
                let shader = gl.create_shader(kind).unwrap();
                gl.shader_source(shader, src);
                gl.compile_shader(shader);
                assert!(
                    gl.get_shader_compile_status(shader),
                    "{}",
                    gl.get_shader_info_log(shader)
                );
                gl.attach_shader(program, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            assert!(
                gl.get_program_link_status(program),
                "{}",
                gl.get_program_info_log(program)
            );
            Self {
                program,
                scratch,
                vao: gl.create_vertex_array().unwrap(),
            }
        }
    }
    pub fn draw(self, ui: &Ui, rect: Rect, effects: [f32; 4], colors: Palette, style: [f32; 4]) {
        if !ui.is_rect_visible(rect) {
            return;
        }
        let p = ui.ctx().pointer_hover_pos().unwrap_or(rect.center()) - rect.min;
        let geom = [
            rect.width(),
            rect.height(),
            (p.x / rect.width()).clamp(0., 1.),
            (p.y / rect.height()).clamp(0., 1.),
        ];
        ui.painter().add(PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(move |info, paint| {
                let gl = paint.gl();
                unsafe {
                    gl.use_program(Some(self.program));
                    gl.bind_vertex_array(Some(self.vao));
                    let loc = |n| gl.get_uniform_location(self.program, n);
                    if effects[1] > 2.5 {
                        let vp = info.viewport_in_pixels();
                        gl.active_texture(glow::TEXTURE0);
                        gl.bind_texture(glow::TEXTURE_2D, Some(self.scratch));
                        gl.copy_tex_image_2d(
                            glow::TEXTURE_2D,
                            0,
                            glow::RGBA,
                            vp.left_px,
                            vp.from_bottom_px,
                            vp.width_px,
                            vp.height_px,
                            0,
                        );
                        gl.uniform_1_i32(loc("backdrop").as_ref(), 0);
                    }
                    gl.uniform_4_f32_slice(loc("mixStyle").as_ref(), &style);
                    gl.uniform_4_f32_slice(loc("effects").as_ref(), &effects);
                    gl.uniform_4_f32_slice(loc("geom").as_ref(), &geom);
                    gl.uniform_3_f32_slice(loc("first").as_ref(), &colors[0]);
                    gl.uniform_3_f32_slice(loc("second").as_ref(), &colors[1]);
                    gl.draw_arrays(glow::TRIANGLES, 0, 3);
                }
            })),
        });
    }
    pub fn destroy(self, gl: &glow::Context) {
        unsafe {
            gl.delete_vertex_array(self.vao);
            gl.delete_texture(self.scratch);
            gl.delete_program(self.program)
        }
    }
}
