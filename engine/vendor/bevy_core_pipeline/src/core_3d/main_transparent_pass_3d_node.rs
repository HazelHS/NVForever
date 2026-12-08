use crate::{
    core_3d::Transparent3d,
    oit::{resolve::OitResolvePipelineId, OrderIndependentTransparencySettings},
};
use bevy_camera::{MainPassResolutionOverride, Viewport};
use bevy_ecs::prelude::*;
use bevy_log::error;
#[cfg(feature = "trace")]
use bevy_log::info_span;
use bevy_render::{
    RenderApp,
    camera::ExtractedCamera,
    diagnostic::RecordDiagnostics,
    extract_component::ExtractComponent,
    render_phase::ViewSortedRenderPhases,
    render_resource::{PipelineCache, RenderPassDescriptor, StoreOp, TextureUsages},
    renderer::{RenderContext, ViewQuery},
    view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
};

/// Allows the transparent pass to discard the view's main depth and multisampled color
/// after their last use. The app must keep later passes from attaching either texture or
/// copying the main depth. Later passes can still read the prepass depth and resolved color.
/// Shared attachments and depth with shader access are retained even on an opted-in view.
#[derive(Component, Clone, Copy, ExtractComponent)]
#[extract_app(RenderApp)]
pub struct DiscardUnusedMainPassAttachments;

fn main_pass_store_ops(
    discard: bool,
    has_oit: bool,
    depth_usage: TextureUsages,
    depth_shared: bool,
    has_resolve_target: bool,
    msaa_color_shared: bool,
) -> (StoreOp, StoreOp) {
    let store = |discard| {
        if discard {
            StoreOp::Discard
        } else {
            StoreOp::Store
        }
    };
    // COPY_SRC is used by the earlier depth prepass to take its own snapshot.
    let depth_is_attachment =
        (depth_usage - TextureUsages::COPY_SRC) == TextureUsages::RENDER_ATTACHMENT;
    (
        store(discard && !has_oit && depth_is_attachment && !depth_shared),
        store(discard && !has_oit && has_resolve_target && !msaa_color_shared),
    )
}

pub fn main_transparent_pass_3d(
    world: &World,
    view: ViewQuery<(
        &ExtractedCamera,
        &ExtractedView,
        &ViewTarget,
        &ViewDepthStencilTexture,
        Option<&MainPassResolutionOverride>,
        Has<OrderIndependentTransparencySettings>,
        Option<&OitResolvePipelineId>,
        Has<DiscardUnusedMainPassAttachments>,
    )>,
    depth_textures: Query<(Entity, &ViewDepthStencilTexture)>,
    view_targets: Query<(Entity, &ViewTarget)>,
    transparent_phases: Res<ViewSortedRenderPhases<Transparent3d>>,
    mut ctx: RenderContext,
) {
    let view_entity = view.entity();

    let (
        camera,
        extracted_view,
        target,
        depth,
        resolution_override,
        has_oit,
        oit_resolve_pipeline_id,
        discard,
    ) = view.into_inner();

    let Some(transparent_phase) = transparent_phases.get(&extracted_view.retained_view_entity)
    else {
        return;
    };

    if !transparent_phase.items.is_empty() {
        #[cfg(feature = "trace")]
        let _main_transparent_pass_3d_span = info_span!("main_transparent_pass_3d").entered();

        let diagnostics = ctx.diagnostic_recorder();
        let diagnostics = diagnostics.as_deref();

        if has_oit {
            // We can't run transparent phase if OitResolvePipelineId is not ready
            // Otherwise we will write to `oit_atomic_counter` and `oit_heads` buffer without resetting them
            // which causes corrupted linked list(can have circular references) on the next pass
            let Some(oit_resolve_pipeline_id) = oit_resolve_pipeline_id else {
                return;
            };
            let pipeline_cache = world.resource::<PipelineCache>();
            if pipeline_cache
                .get_render_pipeline(oit_resolve_pipeline_id.0)
                .is_none()
            {
                return;
            }
        }

        let mut color_attachment = target.get_color_attachment();
        let depth_texture = depth.texture();
        let (depth_store, color_store) = main_pass_store_ops(
            discard,
            has_oit,
            depth_texture.usage(),
            discard
                && depth_textures.iter().any(|(entity, other)| {
                    entity != view_entity && other.texture().id() == depth_texture.id()
                }),
            color_attachment.resolve_target.is_some(),
            discard
                && target.sampled_main_texture().is_some_and(|sampled| {
                    view_targets.iter().any(|(entity, other)| {
                        entity != view_entity
                            && other
                                .sampled_main_texture()
                                .is_some_and(|other| other.id() == sampled.id())
                    })
                }),
        );
        color_attachment.ops.store = color_store;
        let mut render_pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("main_transparent_pass_3d"),
            color_attachments: &[Some(color_attachment)],
            // NOTE: For the transparent pass we load the depth buffer. There should be no
            // need to write to it, but store is set to `true` as a workaround for issue #3776,
            // https://github.com/bevyengine/bevy/issues/3776
            // so that wgpu does not clear the depth buffer.
            // As the opaque and alpha mask passes run first, opaque meshes can occlude
            // transparent ones.
            depth_stencil_attachment: Some(depth.get_attachment(depth_store)),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let pass_span = diagnostics.pass_span(&mut render_pass, "main_transparent_pass_3d");

        if let Some(viewport) =
            Viewport::from_viewport_and_override(camera.viewport.as_ref(), resolution_override)
        {
            render_pass.set_camera_viewport(&viewport);
        }

        if let Err(err) = transparent_phase.render(&mut render_pass, world, view_entity) {
            error!("Error encountered while rendering the transparent phase {err:?}");
        }

        pass_span.end(&mut render_pass);
    }

    // WebGL2 quirk: if ending with a render pass with a custom viewport, the viewport isn't
    // reset for the next render pass so add an empty render pass without a custom viewport
    #[cfg(all(feature = "webgl", target_arch = "wasm32", not(feature = "webgpu")))]
    if camera.viewport.is_some() {
        #[cfg(feature = "trace")]
        let _reset_viewport_pass_3d = info_span!("reset_viewport_pass_3d").entered();
        let pass_descriptor = RenderPassDescriptor {
            label: Some("reset_viewport_pass_3d"),
            color_attachments: &[Some(target.get_color_attachment())],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        };

        ctx.command_encoder().begin_render_pass(&pass_descriptor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREPASS_SOURCE: TextureUsages =
        TextureUsages::RENDER_ATTACHMENT.union(TextureUsages::COPY_SRC);

    #[test]
    fn opted_in_view_discards_depth_and_msaa_source_after_resolving() {
        assert_eq!(
            main_pass_store_ops(true, false, PREPASS_SOURCE, false, true, false),
            (StoreOp::Discard, StoreOp::Discard)
        );
    }

    #[test]
    fn single_sample_color_and_the_default_path_are_stored() {
        assert_eq!(
            main_pass_store_ops(true, false, PREPASS_SOURCE, false, false, false),
            (StoreOp::Discard, StoreOp::Store)
        );
        assert_eq!(
            main_pass_store_ops(false, false, PREPASS_SOURCE, false, true, false),
            (StoreOp::Store, StoreOp::Store)
        );
    }

    #[test]
    fn oit_and_sampled_depth_keep_their_inputs() {
        assert_eq!(
            main_pass_store_ops(true, true, PREPASS_SOURCE, false, true, false),
            (StoreOp::Store, StoreOp::Store)
        );
        assert_eq!(
            main_pass_store_ops(
                true,
                false,
                PREPASS_SOURCE | TextureUsages::TEXTURE_BINDING,
                false,
                true,
                false,
            ),
            (StoreOp::Store, StoreOp::Discard)
        );
    }

    #[test]
    fn each_shared_attachment_is_stored_independently() {
        assert_eq!(
            main_pass_store_ops(true, false, PREPASS_SOURCE, true, true, false),
            (StoreOp::Store, StoreOp::Discard)
        );
        assert_eq!(
            main_pass_store_ops(true, false, PREPASS_SOURCE, false, true, true),
            (StoreOp::Discard, StoreOp::Store)
        );
    }
}
