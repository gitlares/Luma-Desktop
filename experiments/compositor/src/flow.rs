//! Animate the current wallpaper on the GPU. The desktop overlay exists only while fading.
use super::*;
use saver::Sample;
use saver_rules::SaverRules;
use smithay::backend::renderer::{
    Frame, Renderer,
    element::{Element, Id, RenderElement},
    gles::{GlesTexProgram, Uniform, UniformName, UniformType},
};

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
impl Sample {
    // Stable control points allow arbitrary time jumps without keeping a history.
    fn value(&self, i: u32) -> f64 {
        let mut n = self.seed[(i % 4) as usize].wrapping_add(i.wrapping_mul(0x9e3779b9));
        n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
        n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
        f64::from(n ^ (n >> 16)) / 4294967296.
    }
    fn wave(&self, i: u32, rate: f64) -> f32 {
        let k = i * 6;
        let offset = self.value(k) * std::f64::consts::TAU;
        let velocity = rate
            * (0.76 + 0.44 * self.value(k + 1))
            * if self.value(k + 2) < 0.5 { -1. } else { 1. };
        let x = self.value(k + 4) + self.seconds / (11. + 12. * self.value(k + 3));
        let r = x.fract();
        let u = r * r * r * (10. + r * (6. * r - 15.));
        let at = 256 + (x.floor() as u32) * 16 + i;
        let a = self.value(at);
        let b = self.value(at + 16);
        ((offset + velocity * self.seconds + 1.35 * (a + (b - a) * u - 0.5))
            % std::f64::consts::TAU) as f32
    }
    fn uniforms(&self, prefs: SaverRules, aspect: f32, crop: [f32; 4]) -> Vec<Uniform<'static>> {
        let rates = [
            0.41, -0.26, 0.27, -0.38, 0.22, -0.31, 0.21, 0.21, 0.19, 0.32, 0.165, 0.23, 0.29, 0.13,
            0.32, 0.24,
        ];
        let w: [f32; 16] = std::array::from_fn(|i| self.wave(i as u32, rates[i]));
        let flow = |i: usize| {
            let k = 7 + 3 * i;
            let x = [-0.29, 0.34, 0.][i] + 0.21 * w[k].sin();
            let y = [0.07, -0.08, 0.][i] + 0.14 * w[k + 1].cos();
            let power = 0.78 + 0.27 * self.value(135 + i as u32) as f32;
            let radius = [0.5, 0.46, 0.37][i] * (0.87 + 0.23 * self.value(120 + i as u32) as f32);
            [x, y, power * w[k + 2].sin(), radius]
        };
        let f = if prefs.abstract_flow {
            smooth((self.seconds as f32 - 2.) / 15.)
        } else {
            0.
        };
        vec![
            Uniform::new("crop", crop),
            Uniform::new("crest", [w[0], w[1], w[2], w[3]]),
            Uniform::new("light", [w[4], w[5], w[6], aspect.clamp(0.82, 2.3)]),
            Uniform::new("leftFlow", flow(0)),
            Uniform::new("rightFlow", flow(1)),
            Uniform::new("middleFlow", flow(2)),
            Uniform::new(
                "motion",
                (smooth(self.level) * prefs.intensity as f32 / 100., f),
            ),
        ]
    }
}

#[derive(Default)]
pub(super) struct Flow {
    programs: Option<(GlesTexProgram, GlesTexProgram)>,
    overlay: Option<(GlesTexture, bool)>,
}
impl Flow {
    pub fn clear(&mut self) {
        self.overlay = None;
    }
    fn prepare(&mut self, r: &mut GlesRenderer) -> Result<()> {
        if self.programs.is_none() {
            let mut names = vec![UniformName::new("motion", UniformType::_2f)];
            for name in [
                "crop",
                "crest",
                "light",
                "leftFlow",
                "rightFlow",
                "middleFlow",
            ] {
                names.push(UniformName::new(name, UniformType::_4f))
            }
            let flow = r.compile_custom_texture_shader(include_str!("flow.frag"), &names)?;
            let veil = r.compile_custom_texture_shader(
                include_str!("dissolve.frag"),
                &[
                    UniformName::new("spread", UniformType::_2f),
                    UniformName::new("opacity", UniformType::_1f),
                ],
            )?;
            self.programs = Some((flow, veil));
        }
        Ok(())
    }
    pub fn needs_scene(&self, s: Sample) -> bool {
        s.level < 0.90
            && self
                .overlay
                .as_ref()
                .is_none_or(|(_, returning)| *returning != s.returning)
    }
    pub fn elements(
        &mut self,
        r: &mut GlesRenderer,
        view: &heads::View,
        size: (i32, i32),
        paper: &wallpaper::Paper,
        s: Sample,
        prefs: SaverRules,
        scene: &[Draw<'_>],
    ) -> Result<(TextureShaderElement, Option<TextureShaderElement>)> {
        self.prepare(r)?;
        let (width, height) = size;
        let [x, y, w, h] = wallpaper::cover(paper.size, size);
        let (pw, ph) = (paper.size.0 as f64, paper.size.1 as f64);
        let crop = [x / pw, y / ph, w / pw, h / ph].map(|v| v as f32);
        let src = Rectangle::new((x, y).into(), (w, h).into());
        let bg = TextureRenderElement::from_texture_render_buffer(
            (0., 0.),
            &paper.texture,
            None,
            Some(src),
            Some(view.rect.size),
            Kind::Unspecified,
        );
        let (flow, veil) = self.programs.as_ref().unwrap();
        let fluid = TextureShaderElement::new(
            bg,
            flow.clone(),
            s.uniforms(prefs, width as f32 / height as f32, crop),
        );
        if s.level >= 0.90 {
            self.clear();
            return Ok((fluid, None));
        }
        if self.needs_scene(s) {
            let mut tex: GlesTexture = r.create_buffer(Fourcc::Abgr8888, size.into())?;
            {
                let mut target = r.bind(&mut tex)?;
                let mut frame = r.render(&mut target, size.into(), Transform::Normal)?;
                let area = Rectangle::from_size(size.into());
                frame.clear([0.14, 0.12, 0.26, 1.].into(), &[area])?;
                for e in scene.iter().rev() {
                    let dst = e.geometry(view.scale.into());
                    if let Some(mut clip) = dst.intersection(area) {
                        clip.loc -= dst.loc;
                        e.draw(&mut frame, e.src(), dst, &[clip], &[])?;
                    }
                }
                let _ = frame.finish()?;
            }
            self.overlay = Some((tex, s.returning));
        }
        let texture = self.overlay.as_ref().unwrap().0.clone();
        let content = TextureRenderElement::from_static_texture(
            Id::new(),
            r.context_id(),
            (0., 0.),
            texture,
            1,
            Transform::Normal,
            None,
            Some(Rectangle::from_size((width as f64, height as f64).into())),
            Some(view.rect.size),
            None,
            Kind::Unspecified,
        );
        let blur = 12. * smooth(s.level) * view.scale as f32;
        let overlay = TextureShaderElement::new(
            content,
            veil.clone(),
            vec![
                Uniform::new("opacity", 1. - smooth(s.level / 0.90)),
                Uniform::new("spread", (blur / width as f32, blur / height as f32)),
            ],
        );
        Ok((fluid, Some(overlay)))
    }
}
#[test]
fn currents_depend_on_seed_and_stay_continuous() {
    let mut a = Sample {
        seed: [1, 2, 3, 4],
        level: 1.,
        seconds: 28_800.,
        returning: false,
    };
    let b = Sample {
        seed: [4, 3, 2, 1],
        ..a
    };
    let phase = a.wave(0, 0.41).sin();
    assert_ne!(phase, b.wave(0, 0.41).sin());
    a.seconds += 0.001;
    assert!((a.wave(0, 0.41).sin() - phase).abs() < 0.001);
}
