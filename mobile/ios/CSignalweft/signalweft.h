#ifndef SIGNALWEFT_H
#define SIGNALWEFT_H
#include <stddef.h>
#include <stdint.h>
typedef struct SignalweftEngine SignalweftEngine;
SignalweftEngine *sw_create(uint32_t rate);
void sw_destroy(SignalweftEngine *e);
uint32_t sw_module_count(void);
const uint8_t *sw_module_name_ptr(uint32_t code);
size_t sw_module_name_len(uint32_t code);
uint8_t sw_module_inputs(uint32_t code);
uint8_t sw_module_outputs(uint32_t code);
/* Graph operations require stopped playback and exclusive engine ownership. */
uint32_t sw_clear(SignalweftEngine *e);
uint32_t sw_add(SignalweftEngine *e, uint32_t code);
uint32_t sw_remove(SignalweftEngine *e, uint32_t id);
uint32_t sw_connect(SignalweftEngine *e,uint32_t from,uint8_t out,uint32_t to,uint8_t in,double gain);
uint32_t sw_disconnect(SignalweftEngine *e,uint32_t from,uint8_t out,uint32_t to,uint8_t in);
uint32_t sw_frequency(SignalweftEngine *e,uint32_t id,double hz);
/* Declared buffering, not device latency. Path query requires stopped exclusive ownership.
   Nonnegative packs earliest in high 32 bits, latest in low 32 bits.
   -1 unknown, -2 disconnected, -3 invalid engine/node. */
int32_t sw_module_declared_latency_frames(uint32_t code,uint32_t rate);
int64_t sw_declared_path_latency(SignalweftEngine *e,uint32_t id);
/* Monitor mailbox can be changed while a single render callback runs. */
uint32_t sw_monitor(const SignalweftEngine *e,double gain);
/* Caller owns valid, nonoverlapping arrays. Maximum 16384 frames per call.
   Stop and join the render callback before graph edits or destruction. */
uint32_t sw_render_planar(const SignalweftEngine *e,float *left,float *right,size_t frames);
uint32_t sw_render_interleaved(const SignalweftEngine *e,float *output,size_t frames);
/* Local portable review: bytes are copied/decoded within this call.
   Review handles are immutable; destroy only when no queries are active. */
typedef struct SignalweftPatchReview SignalweftPatchReview;
SignalweftPatchReview *sw_patch_review_create(const uint8_t *bytes,size_t len);
void sw_patch_review_destroy(SignalweftPatchReview *review);
/* info: 0 nodes, 1 cables, 2 authored feature count, 3 next id. */
uint32_t sw_patch_review_info(const SignalweftPatchReview *review,uint32_t field);
/* node: 0 authored id, 1 code, 2 x, 3 y, 4 explicit control count. */
uint32_t sw_patch_review_node(const SignalweftPatchReview *review,uint32_t index,uint32_t field);
uint32_t sw_patch_review_control_id(const SignalweftPatchReview *review,uint32_t node,uint32_t index);
double sw_patch_review_control_value(const SignalweftPatchReview *review,uint32_t node,uint32_t index);
double sw_patch_review_frequency(const SignalweftPatchReview *review,uint32_t node);
/* cable: 0 from, 1 out, 2 to, 3 in; invalid integer queries return UINT32_MAX. */
uint32_t sw_patch_review_cable(const SignalweftPatchReview *review,uint32_t index,uint32_t field);
double sw_patch_review_gain(const SignalweftPatchReview *review,uint32_t index);
/* Stopped, exclusive portable import/export. The review is not modified.
   Imported playback is read-only until explicit sw_clear; monitor defaults off. */
uint32_t sw_patch_import_review(SignalweftEngine *e,const SignalweftPatchReview *review);
uint32_t sw_patch_runtime_id(SignalweftEngine *e,uint32_t authored);
size_t sw_patch_export_prepare(SignalweftEngine *e);
const uint8_t *sw_patch_export_ptr(SignalweftEngine *e);
#endif
