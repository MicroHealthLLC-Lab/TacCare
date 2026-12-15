registerProcessor("tap", class extends AudioWorkletProcessor {
  process(i) { if (i[0] && i[0][0]) this.port.postMessage(i[0][0].slice(0)); return true; }
});
