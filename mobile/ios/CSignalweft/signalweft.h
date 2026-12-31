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
#endif
