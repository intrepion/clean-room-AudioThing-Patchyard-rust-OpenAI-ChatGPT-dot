#include <jni.h>
#include <stdint.h>
#include <string.h>
#include "signalweft.h"

#define ENGINE(value) ((SignalweftEngine *)(intptr_t)(value))
#define METHOD(name) Java_com_intrepion_signalweft_RackEngine_##name
#define COMPANION(name) Java_com_intrepion_signalweft_RackEngine_00024Companion_##name
#define UNUSED(x) (void)(x)
static int port(jint index) { return index >= 0 && index <= UINT8_MAX; }

JNIEXPORT jint JNICALL COMPANION(nativeCount)(JNIEnv *env, jobject self) {
    UNUSED(env); UNUSED(self); return (jint)sw_module_count();
}
JNIEXPORT jstring JNICALL COMPANION(nativeName)(JNIEnv *env, jobject self, jint code) {
    UNUSED(self);
    const uint8_t *name = sw_module_name_ptr((uint32_t)code);
    size_t len = sw_module_name_len((uint32_t)code);
    char buffer[128];
    if (!name || len >= sizeof(buffer)) return (*env)->NewStringUTF(env, "");
    memcpy(buffer, name, len); buffer[len] = 0;
    return (*env)->NewStringUTF(env, buffer);
}
JNIEXPORT jint JNICALL COMPANION(nativeInputs)(JNIEnv *env, jobject self, jint code) {
    UNUSED(env); UNUSED(self); return sw_module_inputs((uint32_t)code);
}
JNIEXPORT jint JNICALL COMPANION(nativeOutputs)(JNIEnv *env, jobject self, jint code) {
    UNUSED(env); UNUSED(self); return sw_module_outputs((uint32_t)code);
}
#define REVIEW(h) ((SignalweftPatchReview *)(intptr_t)(h))
JNIEXPORT jlong JNICALL COMPANION(nativeReviewCreate)(JNIEnv *env, jobject self, jbyteArray data) {
    UNUSED(self); if (!data) return 0;
    jsize len=(*env)->GetArrayLength(env,data); if (len<=0||len>512*1024) return 0;
    jbyte *bytes=(*env)->GetByteArrayElements(env,data,NULL); if (!bytes) return 0;
    SignalweftPatchReview *review=sw_patch_review_create((const uint8_t *)bytes,(size_t)len);
    (*env)->ReleaseByteArrayElements(env,data,bytes,JNI_ABORT);return (jlong)(intptr_t)review;
}
JNIEXPORT void JNICALL COMPANION(nativeReviewDestroy)(JNIEnv *env,jobject self,jlong review){
    UNUSED(env);UNUSED(self);sw_patch_review_destroy(REVIEW(review));
}
JNIEXPORT jint JNICALL COMPANION(nativeReviewInfo)(JNIEnv *env,jobject self,jlong review,jint field){
    UNUSED(env);UNUSED(self);return (jint)sw_patch_review_info(REVIEW(review),(uint32_t)field);
}
JNIEXPORT jint JNICALL COMPANION(nativeReviewNode)(JNIEnv *env,jobject self,jlong review,jint index,jint field){
    UNUSED(env);UNUSED(self);return (jint)sw_patch_review_node(REVIEW(review),(uint32_t)index,(uint32_t)field);
}
JNIEXPORT jint JNICALL COMPANION(nativeReviewControlID)(JNIEnv *env,jobject self,jlong review,jint node,jint index){
    UNUSED(env);UNUSED(self);return (jint)sw_patch_review_control_id(REVIEW(review),(uint32_t)node,(uint32_t)index);
}
JNIEXPORT jdouble JNICALL COMPANION(nativeReviewControlValue)(JNIEnv *env,jobject self,jlong review,jint node,jint index){
    UNUSED(env);UNUSED(self);return sw_patch_review_control_value(REVIEW(review),(uint32_t)node,(uint32_t)index);
}
JNIEXPORT jdouble JNICALL COMPANION(nativeReviewFrequency)(JNIEnv *env,jobject self,jlong review,jint node){
    UNUSED(env);UNUSED(self);return sw_patch_review_frequency(REVIEW(review),(uint32_t)node);
}
JNIEXPORT jint JNICALL COMPANION(nativeReviewCable)(JNIEnv *env,jobject self,jlong review,jint index,jint field){
    UNUSED(env);UNUSED(self);return (jint)sw_patch_review_cable(REVIEW(review),(uint32_t)index,(uint32_t)field);
}
JNIEXPORT jdouble JNICALL COMPANION(nativeReviewGain)(JNIEnv *env,jobject self,jlong review,jint index){
    UNUSED(env);UNUSED(self);return sw_patch_review_gain(REVIEW(review),(uint32_t)index);
}
JNIEXPORT jboolean JNICALL METHOD(nativeImportPortable)(JNIEnv *env,jobject self,jlong engine,jlong review){
    UNUSED(env);UNUSED(self);return sw_patch_import_review(ENGINE(engine),REVIEW(review))!=0;
}
JNIEXPORT jint JNICALL METHOD(nativeRuntimeId)(JNIEnv *env,jobject self,jlong engine,jint authored){
    UNUSED(env);UNUSED(self);return authored>0?(jint)sw_patch_runtime_id(ENGINE(engine),(uint32_t)authored):0;
}
JNIEXPORT jbyteArray JNICALL METHOD(nativeExportPortable)(JNIEnv *env,jobject self,jlong engine){
    UNUSED(self);size_t len=sw_patch_export_prepare(ENGINE(engine));const uint8_t *ptr=sw_patch_export_ptr(ENGINE(engine));
    if (!ptr||len==0||len>512*1024) return NULL;
    jbyteArray data=(*env)->NewByteArray(env,(jsize)len);if(!data)return NULL;
    (*env)->SetByteArrayRegion(env,data,0,(jsize)len,(const jbyte *)ptr);return data;
}
JNIEXPORT jint JNICALL COMPANION(nativeModuleDeclaredLatency)(JNIEnv *env, jobject self, jint code, jint rate) {
    UNUSED(env); UNUSED(self);
    return code < 0 || rate < 0 ? -1 : sw_module_declared_latency_frames((uint32_t)code, (uint32_t)rate);
}
JNIEXPORT jlong JNICALL METHOD(nativeDeclaredBuffering)(JNIEnv *env, jobject self, jlong engine, jint id) {
    UNUSED(env); UNUSED(self);
    return id <= 0 ? -3 : (jlong)sw_declared_path_latency(ENGINE(engine), (uint32_t)id);
}
JNIEXPORT jlong JNICALL METHOD(nativeCreate)(JNIEnv *env, jobject self, jint rate) {
    UNUSED(env); UNUSED(self); return (jlong)(intptr_t)sw_create((uint32_t)rate);
}
JNIEXPORT void JNICALL METHOD(nativeDestroy)(JNIEnv *env, jobject self, jlong engine) {
    UNUSED(env); UNUSED(self); sw_destroy(ENGINE(engine));
}
JNIEXPORT jboolean JNICALL METHOD(nativeClear)(JNIEnv *env, jobject self, jlong engine) {
    UNUSED(env); UNUSED(self); return sw_clear(ENGINE(engine)) != 0;
}
JNIEXPORT jint JNICALL METHOD(nativeAdd)(JNIEnv *env, jobject self, jlong engine, jint code) {
    UNUSED(env); UNUSED(self); return (jint)sw_add(ENGINE(engine), (uint32_t)code);
}
JNIEXPORT jboolean JNICALL METHOD(nativeRemove)(JNIEnv *env, jobject self, jlong engine, jint id) {
    UNUSED(env); UNUSED(self); return id > 0 && sw_remove(ENGINE(engine), (uint32_t)id) != 0;
}
JNIEXPORT jboolean JNICALL METHOD(nativeConnect)(JNIEnv *env, jobject self, jlong engine,
    jint from, jint out, jint to, jint in, jdouble gain) {
    UNUSED(env); UNUSED(self);
    return from > 0 && to > 0 && port(out) && port(in) &&
        sw_connect(ENGINE(engine), (uint32_t)from, (uint8_t)out, (uint32_t)to, (uint8_t)in, gain) != 0;
}
JNIEXPORT jboolean JNICALL METHOD(nativeDisconnect)(JNIEnv *env, jobject self, jlong engine,
    jint from, jint out, jint to, jint in) {
    UNUSED(env); UNUSED(self);
    return from > 0 && to > 0 && port(out) && port(in) &&
        sw_disconnect(ENGINE(engine), (uint32_t)from, (uint8_t)out, (uint32_t)to, (uint8_t)in) != 0;
}
JNIEXPORT jboolean JNICALL METHOD(nativeFrequency)(JNIEnv *env, jobject self, jlong engine, jint id, jdouble hz) {
    UNUSED(env); UNUSED(self); return id > 0 && sw_frequency(ENGINE(engine), (uint32_t)id, hz) != 0;
}
JNIEXPORT jboolean JNICALL METHOD(nativeMonitor)(JNIEnv *env, jobject self, jlong engine, jdouble gain) {
    UNUSED(env); UNUSED(self); return sw_monitor(ENGINE(engine), gain) != 0;
}
JNIEXPORT jboolean JNICALL METHOD(nativeRender)(JNIEnv *env, jobject self, jlong engine, jobject output, jint frames) {
    UNUSED(self);
    if (!output || frames < 0 || frames > 16384) return JNI_FALSE;
    void *address = (*env)->GetDirectBufferAddress(env, output);
    jlong capacity = (*env)->GetDirectBufferCapacity(env, output);
    if (!address || (uintptr_t)address % _Alignof(float) != 0 || capacity < (jlong)frames * 8) return JNI_FALSE;
    return sw_render_interleaved(ENGINE(engine), (float *)address, (size_t)frames) != 0;
}
