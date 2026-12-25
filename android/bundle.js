// React Native does not start without a bundle that has these. The plugin itself has no JS.
globalThis.__fbBatchedBridge = {
  callFunctionReturnFlushedQueue: () => null,
  invokeCallbackAndReturnFlushedQueue: () => null,
  flushedQueue: () => null,
};
