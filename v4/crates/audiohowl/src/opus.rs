//! Opus for symphonia, through libopus. YouTube and most music sites send Opus (in WebM or Ogg), and symphonia
//! reads those containers but has no Opus decoder of its own.

use opus2::{Channels, Decoder as Libopus};
use symphonia::core::audio::{AsAudioBufferRef, AudioBuffer, AudioBufferRef, Layout, Signal, SignalSpec};
use symphonia::core::codecs::{
    CodecDescriptor, CodecParameters, Decoder, DecoderOptions, FinalizeResult, CODEC_TYPE_OPUS,
};
use symphonia::core::errors::{decode_error, Result};
use symphonia::core::formats::Packet;

/// Opus always decodes at 48 kHz; the longest packet is 120 ms.
const RATE: u32 = 48_000;
const MOST_FRAMES: usize = 5_760;

pub struct OpusDecoder {
    inner: Libopus,
    params: CodecParameters,
    buf: AudioBuffer<f32>,
    raw: Vec<f32>,
}

// SAFETY: libopus's decoder state is only touched through `&mut self`, so sharing `&OpusDecoder` between threads
// can't race; nothing else here uses unsafe code.
unsafe impl Sync for OpusDecoder {}

impl Decoder for OpusDecoder {
    fn try_new(params: &CodecParameters, _: &DecoderOptions) -> Result<Self> {
        let inner = match Libopus::new(RATE, Channels::Stereo) {
            Ok(d) => d,
            Err(_) => return decode_error("opus: the decoder could not start"),
        };
        Ok(OpusDecoder {
            inner,
            params: params.clone(),
            buf: AudioBuffer::new(MOST_FRAMES as u64, SignalSpec::new_with_layout(RATE, Layout::Stereo)),
            raw: vec![0.0; MOST_FRAMES * 2],
        })
    }
    fn supported_codecs() -> &'static [CodecDescriptor] {
        &[symphonia::core::support_codec!(CODEC_TYPE_OPUS, "opus", "Opus")]
    }
    fn reset(&mut self) {
        let _ = self.inner.reset_state();
    }
    fn codec_params(&self) -> &CodecParameters {
        &self.params
    }
    fn decode(&mut self, packet: &Packet) -> Result<AudioBufferRef<'_>> {
        let frames = match self.inner.decode_float(packet.buf(), &mut self.raw, false) {
            Ok(n) => n,
            Err(_) => return decode_error("opus: a damaged packet"),
        };
        self.buf.clear();
        self.buf.render_reserved(Some(frames));
        for ch in 0..2 {
            for (dst, src) in self.buf.chan_mut(ch).iter_mut().zip(self.raw.chunks_exact(2).map(|f| f[ch])) {
                *dst = src;
            }
        }
        Ok(self.buf.as_audio_buffer_ref())
    }
    fn finalize(&mut self) -> FinalizeResult {
        FinalizeResult::default()
    }
    fn last_decoded(&self) -> AudioBufferRef<'_> {
        self.buf.as_audio_buffer_ref()
    }
}
