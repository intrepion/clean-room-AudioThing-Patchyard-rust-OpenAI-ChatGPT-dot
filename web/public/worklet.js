class SignalVoice extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const instance = new WebAssembly.Instance(options.processorOptions.module);
    this.dsp = instance.exports;
    if (!this.dsp.initialize(sampleRate)) throw Error('Unsupported sample rate');
    this.port.onmessage = ({data}) => {
      if (data.hz !== undefined) this.dsp.frequency(data.hz);
      if (data.gain !== undefined) this.dsp.level(data.gain);
    };
  }
  process(_inputs, outputs) {
    const channels = outputs[0];
    for (let i = 0; i < channels[0].length; i++) {
      const value = this.dsp.sample();
      for (const channel of channels) channel[i] = value;
    }
    return true;
  }
}
registerProcessor('signalweft-voice', SignalVoice);
