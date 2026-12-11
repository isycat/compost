use crate::render::PipelineContext;

/// Color space used to composite overlapping drawing into a scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SceneBlendSpace {
    /// Blend linear RGB using a scene attachment that decodes sRGB on access.
    #[default]
    Linear,
    /// Store and blend premultiplied, sRGB-encoded RGB in a UNORM attachment.
    Srgb,
}

/// A render module that registers pipelines.
pub trait RenderModule: Send + Sync {
    /// Whether all pipelines registered here can use an encoded-sRGB scene.
    ///
    /// A renderer only selects that scene when all modules support it. The
    /// legacy linear attachment and shader contract remain the default for
    /// custom modules. A supporting module must still handle linear scenes.
    fn supports_srgb_scene(&self) -> bool {
        false
    }

    /// Registers pipelines using the provided context.
    fn register_pipelines(&self, context: &mut PipelineContext<'_>);
}

impl RenderModule for Vec<Box<dyn RenderModule>> {
    fn supports_srgb_scene(&self) -> bool {
        !self.is_empty() && self.iter().all(|module| module.supports_srgb_scene())
    }

    fn register_pipelines(&self, context: &mut PipelineContext<'_>) {
        for module in self {
            module.register_pipelines(context);
        }
    }
}

pub(crate) fn scene_blend_space(modules: &[Box<dyn RenderModule>]) -> SceneBlendSpace {
    if !modules.is_empty() && modules.iter().all(|module| module.supports_srgb_scene()) {
        SceneBlendSpace::Srgb
    } else {
        SceneBlendSpace::Linear
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Legacy;
    struct Compatible;

    impl RenderModule for Legacy {
        fn register_pipelines(&self, _: &mut PipelineContext<'_>) {}
    }

    impl RenderModule for Compatible {
        fn register_pipelines(&self, _: &mut PipelineContext<'_>) {}

        fn supports_srgb_scene(&self) -> bool {
            true
        }
    }

    #[test]
    fn legacy_custom_module_keeps_the_linear_scene_contract() {
        assert_eq!(scene_blend_space(&[]), SceneBlendSpace::Linear);
        assert_eq!(
            scene_blend_space(&[Box::new(Compatible)]),
            SceneBlendSpace::Srgb
        );
        assert_eq!(
            scene_blend_space(&[Box::new(Compatible), Box::new(Legacy)]),
            SceneBlendSpace::Linear
        );
        let nested: Vec<Box<dyn RenderModule>> = vec![Box::new(Compatible), Box::new(Legacy)];
        assert_eq!(
            scene_blend_space(&[Box::new(nested)]),
            SceneBlendSpace::Linear
        );
    }
}
