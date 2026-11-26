//! Host work that a host library records into a title's command list in
//! place of a console one (the host's FidelityFX upscaler): the host
//! device, a title texture's host copy in the state the library is told,
//! and recording onto either an immediate host list or a `VICTORY_THIN=1`
//! deferred stream.

use windows::Win32::Graphics::Direct3D12::{
    ID3D12Device, ID3D12GraphicsCommandList, ID3D12Resource,
};

use crate::object::Object;

/// The host D3D12 device, created on first use; `None` without a host GPU.
pub fn host_device() -> Option<ID3D12Device> {
    crate::host::host().map(|h| h.device.clone())
}

/// Whether `resource` currently has a host texture copy (for synchronous
/// validation on the title's thread when `VICTORY_THIN=1` defers recording).
pub fn has_host_texture(resource: *const Object, state: u32) -> bool {
    let Some(texture) = crate::resource::host_resource(resource) else {
        return false;
    };
    crate::host::legal_state(texture, state) == state
}

/// A title texture's host copy, moved to the host resource `state` in the
/// title list `list`, and the state it is in: `state` without the bits the
/// host copy cannot take (see `host::legal_state`). What the list records
/// next finds it there and must leave it there. The list holds the texture
/// until it is reset. `None` for a buffer, or without a host list.
pub fn host_texture(
    list: *const Object,
    resource: *const Object,
    state: u32,
) -> Option<(ID3D12Resource, u32)> {
    let host = crate::list::host_list(list)?;
    let texture = crate::resource::host_resource(resource)?.clone();
    crate::list::ensure_state(host, resource, state);
    let state = crate::host::legal_state(&texture, state);
    Some((texture, state))
}

/// Runs `f` with the host list behind the real recording list `list` (open for
/// recording); `None` without one. What `f` binds (descriptor heaps, root
/// signatures, pipeline) is replaced before the list's next draw or dispatch.
pub fn record<R>(
    list: *const Object,
    f: impl FnOnce(&ID3D12GraphicsCommandList) -> R,
) -> Option<R> {
    let mut out = None;
    crate::list::with_state(list, |host, state| {
        out = Some(f(&host.list));
        state.host_state_lost();
    });
    out
}

/// Runs `f(real_list)` in exact command order: deferred onto `Recording::back`
/// if `list` is a `VICTORY_THIN=1` stream, or immediately on `list` otherwise.
/// Returns `false` if `list` is neither open in `thin` nor backed by a host list.
pub fn defer_or_record(
    list: *const Object,
    f: impl FnOnce(*const Object) + Send + 'static,
) -> bool {
    if crate::list::thin_record_external(list, f) {
        return true;
    }
    false
}
