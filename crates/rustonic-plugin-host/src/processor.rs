/// An audio processing unit that the engine can run: a built-in effect or a hosted plugin.
///
/// `process` is called on the audio thread, so implementations must not allocate, lock or block.
pub trait AudioProcessor: Send {
    /// Processes one block. `inputs` and `outputs` hold one slice per channel, all the same length.
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]);

    /// Delay in samples that the processor adds, used for latency compensation.
    fn latency_samples(&self) -> u32 {
        0
    }
}
