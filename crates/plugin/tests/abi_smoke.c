/* Independent host for our own freshly built plugin; no external plugin scanning. */
#include <assert.h>
#include <dlfcn.h>
#include <math.h>
#include <stdio.h>
#include <string.h>
#include <clap/clap.h>
#include <clap/ext/audio-ports.h>
#include <clap/ext/params.h>
#include <clap/ext/state.h>
#include <clap/ext/latency.h>

static unsigned rescans=0;
static void host_rescan(const clap_host_t *h,clap_param_rescan_flags flags){(void)h;assert(flags==CLAP_PARAM_RESCAN_VALUES);rescans++;}
static const clap_host_params_t host_parameters={host_rescan,NULL,NULL};
static const void *host_ext(const clap_host_t *h,const char *id) { (void)h; return strcmp(id,CLAP_EXT_PARAMS)==0?&host_parameters:NULL; }
static void host_noop(const clap_host_t *h) { (void)h; }
static uint32_t events_size(const clap_input_events_t *list) {
    return list->ctx ? 1 : 0;
}
static const clap_event_header_t *events_get(const clap_input_events_t *list,uint32_t i) {
    return i == 0 ? list->ctx : NULL;
}
typedef struct {
    uint32_t size;
    const clap_event_header_t *event[4];
} EventList;
static uint32_t multi_size(const clap_input_events_t *list) {
    const EventList *events=list->ctx; return events->size;
}
static const clap_event_header_t *multi_get(const clap_input_events_t *list,uint32_t i) {
    const EventList *events=list->ctx; return i<events->size && i<4 ? events->event[i] : NULL;
}
static clap_event_param_value_t gain(double value,uint32_t time) {
    clap_event_param_value_t e = {0};
    e.header.size=sizeof e; e.header.time=time;
    e.header.space_id=CLAP_CORE_EVENT_SPACE_ID; e.header.type=CLAP_EVENT_PARAM_VALUE;
    e.param_id=1; e.note_id=-1; e.port_index=-1; e.channel=-1; e.key=-1; e.value=value;
    return e;
}
typedef struct { unsigned char bytes[64];size_t pos,len; int fail; } MemoryStream;
static int64_t state_write(const clap_ostream_t *s,const void *data,uint64_t size){
    MemoryStream *m=s->ctx;if(m->fail)return -1;if(size>3)size=3;
    if(size>sizeof(m->bytes)-m->pos)return -1;
    memcpy(m->bytes+m->pos,data,(size_t)size);m->pos+=(size_t)size;m->len=m->pos;return (int64_t)size;
}
static int64_t state_read(const clap_istream_t *s,void *data,uint64_t size){
    MemoryStream *m=s->ctx;if(m->fail)return -1;if(size>2)size=2;
    if(size>m->len-m->pos)size=m->len-m->pos;
    memcpy(data,m->bytes+m->pos,(size_t)size);m->pos+=(size_t)size;return (int64_t)size;
}
int main(int argc,char **argv) {
    assert(argc==2);
    void *lib=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);
    if(!lib) { fprintf(stderr,"%s\n",dlerror()); return 1; }
    const clap_plugin_entry_t *entry=dlsym(lib,"clap_entry");
    assert(entry && entry->clap_version.major==1 && entry->clap_version.minor==2);
    assert(!entry->get_factory(CLAP_PLUGIN_FACTORY_ID));
    assert(entry->init(argv[1]) && entry->init(argv[1]));
    entry->deinit();
    assert(!entry->get_factory("unknown"));
    const clap_plugin_factory_t *factory=entry->get_factory(CLAP_PLUGIN_FACTORY_ID);
    assert(factory && factory->get_plugin_count(factory)==1);
    assert(!factory->get_plugin_descriptor(factory,1));
    const clap_plugin_descriptor_t *desc=factory->get_plugin_descriptor(factory,0);
    assert(desc && strcmp(desc->id,"com.intrepion.signalweft.stereo")==0);
    clap_host_t host={CLAP_VERSION_INIT, NULL, "Signalweft test host", "Intrepion", "", "1", host_ext,host_noop,host_noop,host_noop};
    assert(!factory->create_plugin(factory,&host,"unknown"));
    const clap_plugin_t *p=factory->create_plugin(factory,&host,desc->id);
    const clap_plugin_t *other=factory->create_plugin(factory,&host,desc->id);
    assert(p && other && p!=other && p->init(p) && other->init(other));
    assert(!p->get_extension(p,"unknown"));
    const clap_plugin_audio_ports_t *ports=p->get_extension(p,CLAP_EXT_AUDIO_PORTS);
    const clap_plugin_params_t *params=p->get_extension(p,CLAP_EXT_PARAMS);
    const clap_plugin_state_t *state=p->get_extension(p,CLAP_EXT_STATE);
    assert(state && ports && params && ports->count(p,true)==1 && ports->count(p,false)==1);
    clap_audio_port_info_t in_info,out_info;
    assert(ports->get(p,0,true,&in_info) && ports->get(p,0,false,&out_info));
    assert(in_info.channel_count==2 && out_info.channel_count==2 && in_info.in_place_pair==out_info.id);
    assert(!ports->get(p,1,true,&in_info));
    clap_param_info_t info;
    assert(params->count(p)==1 && params->get_info(p,0,&info));
    assert(info.id==1 && info.default_value==0 && info.min_value==0 && info.max_value==0.2);
    assert(strcmp(info.name,"Output gain")==0 && info.module[0]==0);
    assert(info.flags==(CLAP_PARAM_IS_AUTOMATABLE|CLAP_PARAM_REQUIRES_PROCESS));
    assert(!params->get_info(p,1,&info) && !params->get_info(p,0,NULL));
    char text[32]; double value;
    assert(params->value_to_text(p,1,.1234,text,sizeof text));
    assert(params->text_to_value(p,1,text,&value) && value==.1234);
    const double exact[]={0.,.12345678901234567,1e-15,0.2};
    for(unsigned j=0;j<sizeof exact/sizeof exact[0];j++){
        assert(params->value_to_text(p,1,exact[j],text,sizeof text));
        assert(params->text_to_value(p,1,text,&value) && value==exact[j]);
    }
    assert(!params->text_to_value(p,1,"nan",&value));
    assert(!params->text_to_value(p,2,"0.1",&value));
    assert(!params->value_to_text(p,2,.1,text,sizeof text));
    assert(!params->value_to_text(p,1,.1,NULL,sizeof text));
    assert(!params->value_to_text(p,1,.1,text,2));
    assert(!p->activate(p,0,1,1024) && !p->start_processing(p));
    assert(p->activate(p,48000,1,1024) && p->start_processing(p));
    const clap_plugin_latency_t *latency=p->get_extension(p,CLAP_EXT_LATENCY);
    assert(latency && latency->get(p)==0);
    enum { N=1024 };
    float left[N+1],right[N+1],out_left[N+1],out_right[N+1],expected_left[N],expected_right[N];
    for(int i=0;i<=N;i++){left[i]=.8f;right[i]=-.3f;out_left[i]=out_right[i]=99;}
    float *ins[]={left,right}, *outs[]={out_left,out_right};
    clap_audio_buffer_t input={ins,NULL,2,0,3},output={outs,NULL,2,0,0};
    clap_input_events_t ev={NULL,events_size,events_get};
    clap_process_t block={0,N,NULL,&input,&output,1,1,&ev,NULL};
    assert(p->process(p,&block)==CLAP_PROCESS_CONTINUE);
    for(int i=0;i<N;i++) assert(out_left[i]==0 && out_right[i]==0);
    assert(out_left[N]==99 && out_right[N]==99);
    clap_event_param_value_t change=gain(.2,256);
    ev.ctx=&change;
    p->reset(p);
    assert(p->process(p,&block)==CLAP_PROCESS_CONTINUE);
    for(int i=0;i<256;i++) assert(out_left[i]==0 && out_right[i]==0);
    assert(out_left[N-1]>.15f && out_right[N-1]<-.05f);
    assert(params->get_value(p,1,&value) && value==.2);
    assert(params->get_value(other,1,&value) && value==0);
    MemoryStream saved={0};
    clap_ostream_t writer={&saved,state_write};clap_istream_t reader={&saved,state_read};
    assert(state->save(p,&writer) && saved.len==20);saved.pos=0;
    assert(state->load(other,&reader) && rescans==1);
    assert(params->get_value(other,1,&value) && value==.2);
    saved.pos=0;saved.bytes[8]^=1;
    assert(!state->load(p,&reader));assert(params->get_value(p,1,&value) && value==.2);
    saved.bytes[8]^=1;saved.pos=0;saved.len=19;
    assert(!state->load(p,&reader));saved.len=20;
    saved.pos=0;saved.len=21;assert(!state->load(p,&reader));saved.len=20;
    saved.pos=0;saved.fail=1;assert(!state->load(p,&reader));saved.fail=0;
    change=gain(0,0);ev.ctx=&change;params->flush(p,&ev,NULL);
    assert(params->get_value(p,1,&value) && value==0);
    saved.pos=0;assert(state->load(p,&reader) && rescans==2);
    assert(params->get_value(p,1,&value) && value==.2);
    ev.ctx=NULL;p->reset(p);assert(p->process(p,&block)==CLAP_PROCESS_CONTINUE);
    assert(out_left[N-1]>.15f);
    assert(params->get_value(p,1,&value) && value==.2);
    // Reset and exact in-place processing use the same shared stereo graph.
    change=gain(.1,0); ev.ctx=&change;
    params->flush(p,&ev,NULL);
    ev.ctx=NULL; p->reset(p);
    assert(p->process(p,&block)==CLAP_PROCESS_CONTINUE);
    memcpy(expected_left,out_left,sizeof expected_left); memcpy(expected_right,out_right,sizeof expected_right);
    p->reset(p); outs[0]=left; outs[1]=right;
    assert(p->process(p,&block)==CLAP_PROCESS_CONTINUE);
    assert(!memcmp(expected_left,left,sizeof expected_left) && !memcmp(expected_right,right,sizeof expected_right));
    outs[0]=left+1;
    assert(p->process(p,&block)==CLAP_PROCESS_ERROR);
    outs[0]=out_left; outs[1]=out_right;
    change=gain(NAN,0); ev.ctx=&change;
    assert(p->process(p,&block)==CLAP_PROCESS_ERROR);
    for(int i=0;i<N;i++) assert(out_left[i]==0 && out_right[i]==0);
    assert(params->get_value(p,1,&value) && value==.1);
    // A block-start host snapshot and a mid-block tempo/seek change coexist with ordered automation.
    clap_event_transport_t transport={0}, seek={0};
    transport.header.size=sizeof transport; transport.header.type=CLAP_EVENT_TRANSPORT;
    transport.flags=CLAP_TRANSPORT_HAS_TEMPO|CLAP_TRANSPORT_HAS_BEATS_TIMELINE|CLAP_TRANSPORT_IS_PLAYING;
    transport.tempo=120; transport.song_pos_beats=3*CLAP_BEATTIME_FACTOR;
    transport.flags|=CLAP_TRANSPORT_HAS_TIME_SIGNATURE|CLAP_TRANSPORT_HAS_SECONDS_TIMELINE|CLAP_TRANSPORT_IS_LOOP_ACTIVE;
    transport.tsig_num=7;transport.tsig_denom=8;
    transport.loop_start_beats=0;transport.loop_end_beats=16*CLAP_BEATTIME_FACTOR;
    transport.song_pos_seconds=2*CLAP_SECTIME_FACTOR;
    transport.loop_start_seconds=0;transport.loop_end_seconds=8*CLAP_SECTIME_FACTOR;
    seek=transport; seek.header.time=512; seek.tempo=90; seek.song_pos_beats=9*CLAP_BEATTIME_FACTOR;
    clap_event_param_value_t zero=gain(0,0), on=gain(.2,256), off=gain(0,768);
    EventList mixed={4,{&zero.header,&on.header,&seek.header,&off.header}};
    clap_input_events_t multi={&mixed,multi_size,multi_get};
    block.transport=&transport; block.in_events=&multi;
    for(int j=0;j<N;j++){ left[j]=.8f;right[j]=-.3f; }
    p->reset(p);
    assert(p->process(p,&block)==CLAP_PROCESS_CONTINUE);
    for(int j=0;j<256;j++) assert(out_left[j]==0 && out_right[j]==0);
    assert(out_left[767]>.1f && out_left[N-1]<out_left[767]);
    assert(params->get_value(p,1,&value) && value==0);
    // Valid host tempos outside the bounded internal clock must not drop audio.
    transport.tempo=480;seek.tempo=12;
    p->reset(p);assert(p->process(p,&block)==CLAP_PROCESS_CONTINUE);
    assert(out_left[767]>.1f && out_left[N-1]<out_left[767]);
    transport.tempo=120;seek.tempo=90;
    // Invalid event ordering or malformed snapshot rejects the entire block/automation list.
    mixed.event[0]=&on.header; mixed.event[1]=&zero.header;
    assert(p->process(p,&block)==CLAP_PROCESS_ERROR);
    assert(params->get_value(p,1,&value) && value==0);
    mixed.event[0]=&zero.header; mixed.event[1]=&on.header;
    transport.tsig_denom=0;
    assert(p->process(p,&block)==CLAP_PROCESS_ERROR);
    assert(params->get_value(p,1,&value) && value==0);
    transport.tsig_denom=8;transport.loop_end_beats=0;
    assert(p->process(p,&block)==CLAP_PROCESS_ERROR);
    assert(params->get_value(p,1,&value) && value==0);
    transport.loop_end_beats=16*CLAP_BEATTIME_FACTOR;
    transport.tempo=NAN;
    assert(p->process(p,&block)==CLAP_PROCESS_ERROR);
    assert(params->get_value(p,1,&value) && value==0);
    block.transport=NULL; block.in_events=&ev;
    ev.ctx=NULL;
    block.frames_count=N+1;
    assert(p->process(p,&block)==CLAP_PROCESS_ERROR);
    block.frames_count=N; output.channel_count=1;
    assert(p->process(p,&block)==CLAP_PROCESS_ERROR);
    output.channel_count=2;
    p->stop_processing(p); p->deactivate(p);
    assert(p->activate(p,44100,1,N) && p->start_processing(p));
    assert(latency->get(p)==0);
    assert(p->process(p,&block)==CLAP_PROCESS_CONTINUE);
    // CLAP 1.2.11 allows quiescent deactivation without an explicit stop.
    p->deactivate(p);
    p->destroy(p); other->destroy(other);
    entry->deinit();
    assert(!entry->get_factory(CLAP_PLUGIN_FACTORY_ID));
    assert(dlclose(lib)==0);
    puts("Independent CLAP C host: entry, factory, ports, params, two instances, silence, timed gain, reset, exact in-place, invalid blocks, and reactivation passed.");
}
