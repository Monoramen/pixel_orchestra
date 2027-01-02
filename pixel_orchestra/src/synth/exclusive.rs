//! Быстрый режим: устройство занято только игрой, а буфер короткий. Так же делает Ableton.
//! Обычный режим держит впрок больше 20 мс и ещё столько же добавляет система, а здесь выходит около 5 мс.
//! Пока он включён, другие программы на этом устройстве молчат.

use std::{
    num::NonZeroU32,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use audioadapter_buffers::direct::InterleavedSlice;
use bevy::log::{info, warn};
use bevy_seedling::firewheel::{
    ActivateInfo, FirewheelContext, backend::BackendProcessInfo, node::StreamStatus,
    processor::FirewheelProcessor,
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
        Media::Audio::{
            AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED, AUDCLNT_SHAREMODE_EXCLUSIVE,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK, Endpoints::IAudioEndpointVolume, IAudioClient,
            IAudioClock, IAudioRenderClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
            WAVEFORMATEX, WAVEFORMATEXTENSIBLE, WAVEFORMATEXTENSIBLE_0, eConsole, eRender,
        },
        System::{
            Com::{
                CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
                CoUninitialize,
            },
            Threading::{AvSetMmThreadCharacteristicsW, CreateEventW, WaitForSingleObject},
        },
    },
    core::{GUID, HSTRING, Result, w},
};

/// Короче на слух уже не отличить, а щелчков от нехватки времени больше. В единицах по 100 нс.
const PERIOD: i64 = 50_000;
const CHANNELS: u16 = 2;
/// Устройство молчит дольше — значит, его отключили.
const SILENT_MS: u32 = 500;
const OPEN_TIME: Duration = Duration::from_secs(3);
/// Как часто смотреть на громкость в системе, в блоках.
const VOLUME_BLOCKS: u32 = 20;

const SPEAKERS_FRONT: u32 = 3;
const HAS_HARDWARE_VOLUME: u32 = 1;
const TAG_PCM: u16 = 1;
const TAG_EXTENSIBLE: u16 = 0xFFFE;
const SUBTYPE_PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);

/// Сэмплы в том виде, в каком их берёт звуковая карта.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Samples {
    Bits32,
    /// 24 значащих бита в старших разрядах четырёх байт.
    Bits24,
    Bits16,
}

impl Samples {
    const ALL: [Self; 3] = [Self::Bits32, Self::Bits24, Self::Bits16];

    fn bits(self) -> (u16, u16) {
        match self {
            Self::Bits32 => (32, 32),
            Self::Bits24 => (32, 24),
            Self::Bits16 => (16, 16),
        }
    }

    fn format(self, rate: u32) -> WAVEFORMATEXTENSIBLE {
        let (size, valid) = self.bits();
        let frame = CHANNELS * size / 8;
        let is_long = size > 16;
        WAVEFORMATEXTENSIBLE {
            Format: WAVEFORMATEX {
                wFormatTag: if is_long { TAG_EXTENSIBLE } else { TAG_PCM },
                nChannels: CHANNELS,
                nSamplesPerSec: rate,
                nAvgBytesPerSec: rate * u32::from(frame),
                nBlockAlign: frame,
                wBitsPerSample: size,
                cbSize: if is_long { 22 } else { 0 },
            },
            Samples: WAVEFORMATEXTENSIBLE_0 {
                wValidBitsPerSample: valid,
            },
            dwChannelMask: SPEAKERS_FRONT,
            SubFormat: SUBTYPE_PCM,
        }
    }

    /// Пишет сэмплы от −1 до 1 подряд, как их ждёт карта.
    fn write(self, from: &[f32], to: &mut [u8]) {
        match self {
            Self::Bits16 => {
                for (sample, bytes) in from.iter().zip(to.as_chunks_mut().0) {
                    let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round();
                    *bytes = (value as i16).to_le_bytes();
                }
            }
            Self::Bits24 | Self::Bits32 => {
                let (size, valid) = self.bits();
                let empty = size - valid;
                let top = f64::from(i32::MAX >> empty);
                for (sample, bytes) in from.iter().zip(to.as_chunks_mut().0) {
                    let value = (f64::from(sample.clamp(-1.0, 1.0)) * top).round();
                    *bytes = ((value as i32) << empty).to_le_bytes();
                }
            }
        }
    }
}

/// Что получилось открыть.
#[derive(Clone, Copy)]
struct Opened {
    rate: NonZeroU32,
    frames: u32,
    samples: Samples,
}

/// Поток, который кормит устройство. Останавливается, когда его выбрасывают.
pub struct Exclusive {
    rate: NonZeroU32,
    is_stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Exclusive {
    /// `id` — имя устройства в Windows, без него берётся устройство системы.
    /// Прежний поток к этому времени уже должен быть остановлен.
    pub fn open(
        context: &mut FirewheelContext,
        id: Option<String>,
        block: NonZeroU32,
    ) -> std::result::Result<Self, String> {
        let is_stopped = Arc::new(AtomicBool::new(false));
        let (ready, opened) = mpsc::channel();
        let (give, processor) = mpsc::channel();
        let stop = is_stopped.clone();
        let thread = std::thread::Builder::new()
            .name("exclusive audio".into())
            .spawn(move || {
                if let Err(error) = run(id, block, &ready, &processor, &stop) {
                    warn!("Быстрый режим остановлен: {error}");
                    // Если открыть не вышло, причину ждёт `open`.
                    ready.send(Err(error.to_string())).ok();
                }
            })
            .map_err(|error| error.to_string())?;
        let opened: Opened = opened
            .recv_timeout(OPEN_TIME)
            .map_err(|error| error.to_string())??;
        let processor = context
            .activate(ActivateInfo {
                sample_rate: opened.rate,
                max_block_frames: block,
                num_stream_in_channels: 0,
                num_stream_out_channels: CHANNELS.into(),
                input_to_output_latency_seconds: 0.0,
            })
            .map_err(|error| error.to_string())?;
        give.send(processor)
            .map_err(|_| "устройство пропало".to_string())?;
        info!(
            "Быстрый режим: {} Гц, {} сэмплов, {:?}",
            opened.rate, opened.frames, opened.samples
        );
        Ok(Self {
            rate: opened.rate,
            is_stopped,
            thread: Some(thread),
        })
    }

    pub fn rate(&self) -> NonZeroU32 {
        self.rate
    }

    /// Устройство на месте и просит звук.
    pub fn is_running(&self) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|thread| !thread.is_finished())
    }
}

impl Drop for Exclusive {
    fn drop(&mut self) {
        self.is_stopped.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

/// COM живёт, пока жив этот страж, а объекты COM должны умереть раньше.
struct Com;

impl Com {
    fn start() -> Result<Self> {
        // SAFETY: поток свой и новый, на каждый вызов приходится один `CoUninitialize`.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: пара к `CoInitializeEx` в `start`.
        unsafe { CoUninitialize() }
    }
}

struct Signal(HANDLE);

impl Drop for Signal {
    fn drop(&mut self) {
        // SAFETY: событие создано в `Card::open` и больше никем не закрывается.
        unsafe { CloseHandle(self.0).ok() };
    }
}

struct Card {
    client: IAudioClient,
    render: IAudioRenderClient,
    clock: IAudioClock,
    signal: Signal,
    volume: Volume,
    opened: Opened,
}

impl Card {
    fn open(id: Option<String>) -> Result<Self> {
        // SAFETY: COM в этом потоке запущен, указатели ведут на живые местные значения.
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = match id {
                Some(id) => devices.GetDevice(&HSTRING::from(id))?,
                None => devices.GetDefaultAudioEndpoint(eRender, eConsole)?,
            };
            let mix = device
                .Activate::<IAudioClient>(CLSCTX_ALL, None)?
                .GetMixFormat()?;
            let rate = (*mix).nSamplesPerSec;
            CoTaskMemFree(Some(mix.cast_const().cast()));

            let mut last = None;
            for samples in Samples::ALL {
                match open_client(&device, samples, rate) {
                    Ok(client) => {
                        let signal = Signal(CreateEventW(None, false, false, None)?);
                        client.SetEventHandle(signal.0)?;
                        return Ok(Self {
                            render: client.GetService()?,
                            clock: client.GetService()?,
                            signal,
                            volume: Volume::of(&device)?,
                            opened: Opened {
                                rate: NonZeroU32::new(rate).unwrap_or(NonZeroU32::MIN),
                                frames: client.GetBufferSize()?,
                                samples,
                            },
                            client,
                        });
                    }
                    Err(error) => last = Some(error),
                }
            }
            Err(last.unwrap_or_else(windows::core::Error::empty))
        }
    }

    /// Пишет в карту один буфер. `fill` получает его целиком.
    fn write(&self, fill: impl FnOnce(&mut [u8])) -> Result<()> {
        let Opened {
            frames, samples, ..
        } = self.opened;
        let length = frames as usize * usize::from(CHANNELS * samples.bits().0 / 8);
        // SAFETY: карта отдаёт место ровно под `frames` кадров открытого формата до `ReleaseBuffer`.
        unsafe {
            let place = self.render.GetBuffer(frames)?;
            fill(std::slice::from_raw_parts_mut(place, length));
            self.render.ReleaseBuffer(frames, 0)
        }
    }

    /// Сколько секунд звука карта уже сыграла.
    fn played(&self) -> Result<f64> {
        let mut position = 0;
        // SAFETY: указатель ведёт на местное значение.
        unsafe {
            let frequency = self.clock.GetFrequency()?;
            self.clock.GetPosition(&mut position, None)?;
            Ok(position as f64 / frequency.max(1) as f64)
        }
    }
}

fn open_client(device: &IMMDevice, samples: Samples, rate: u32) -> Result<IAudioClient> {
    let format = samples.format(rate);
    let start = |period: i64| -> (Result<()>, Result<IAudioClient>) {
        // SAFETY: формат живёт до конца вызова, и `cbSize` говорит, есть ли у него продолжение.
        unsafe {
            let client = match device.Activate::<IAudioClient>(CLSCTX_ALL, None) {
                Ok(client) => client,
                Err(error) => return (Ok(()), Err(error)),
            };
            let result = client.Initialize(
                AUDCLNT_SHAREMODE_EXCLUSIVE,
                AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                period,
                period,
                (&raw const format).cast(),
                None,
            );
            (result, Ok(client))
        }
    };
    let mut shortest = 0;
    // SAFETY: указатель ведёт на местное значение.
    unsafe {
        device
            .Activate::<IAudioClient>(CLSCTX_ALL, None)?
            .GetDevicePeriod(None, Some(&mut shortest))?;
    }
    let (result, client) = start(PERIOD.max(shortest));
    let client = client?;
    match result {
        Err(error) if error.code() == AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED => {
            // Карта назвала ближайший размер, который ей подходит. Просить надо заново.
            // SAFETY: после этой ошибки `GetBufferSize` разрешён.
            let frames = unsafe { client.GetBufferSize()? };
            let period = (1e7 * f64::from(frames) / f64::from(rate)).round() as i64;
            drop(client);
            let (result, client) = start(period);
            result?;
            client
        }
        result => {
            result?;
            Ok(client)
        }
    }
}

/// Громкость в системе. В этом режиме Windows сама её не применяет, если у карты нет своей ручки:
/// без этого в наушниках внезапно стало бы в полную силу.
struct Volume(Option<IAudioEndpointVolume>);

impl Volume {
    fn of(device: &IMMDevice) -> Result<Self> {
        // SAFETY: обычные вызовы COM.
        unsafe {
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let has_own = volume.QueryHardwareSupport()? & HAS_HARDWARE_VOLUME != 0;
            Ok(Self((!has_own).then_some(volume)))
        }
    }

    fn gain(&self) -> Result<f32> {
        let Some(volume) = &self.0 else {
            return Ok(1.0);
        };
        // SAFETY: обычные вызовы COM.
        unsafe {
            if volume.GetMute()?.as_bool() {
                return Ok(0.0);
            }
            Ok(gain(volume.GetMasterVolumeLevel()?))
        }
    }
}

fn gain(decibels: f32) -> f32 {
    10.0_f32.powf(decibels.min(0.0) / 20.0)
}

/// Вся жизнь звукового потока.
fn run(
    id: Option<String>,
    block: NonZeroU32,
    ready: &Sender<std::result::Result<Opened, String>>,
    processor: &Receiver<FirewheelProcessor>,
    is_stopped: &AtomicBool,
) -> Result<()> {
    let _com = Com::start()?;
    let card = Card::open(id)?;
    let mut task = 0;
    // SAFETY: указатель ведёт на местное значение. Не вышло — поток работает с обычным приоритетом.
    if let Err(error) = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task) } {
        warn!("Звуковой поток без высшего приоритета: {error}");
    }
    ready.send(Ok(card.opened)).ok();
    // Движок не достался: игра передумала.
    let Ok(mut processor) = processor.recv_timeout(OPEN_TIME) else {
        return Ok(());
    };
    let Opened {
        rate,
        frames,
        samples,
    } = card.opened;
    let channels = usize::from(CHANNELS);
    let period = f64::from(frames) / f64::from(rate.get());
    let mut sound = vec![0.0; frames as usize * channels];
    let mut gain = card.volume.gain()?;
    let mut target = gain;

    // Первый буфер — тишина: карте нужно с чего-то начать.
    card.write(|place| place.fill(0))?;
    // SAFETY: клиент открыт, событие и первый буфер ему отданы.
    unsafe { card.client.Start()? };
    let begun = Instant::now();
    let mut last = begun;
    let mut late = 0;
    let mut blocks = 1_u32;
    let result = loop {
        // SAFETY: событие живёт дольше цикла.
        if unsafe { WaitForSingleObject(card.signal.0, SILENT_MS) } != WAIT_OBJECT_0 {
            break Err(windows::core::Error::new(
                windows::Win32::Media::Audio::AUDCLNT_E_DEVICE_INVALIDATED,
                "устройство перестало просить звук",
            ));
        }
        if is_stopped.load(Ordering::Relaxed) {
            break Ok(());
        }
        let now = Instant::now();
        let is_late = (now - last).as_secs_f64() > period * 1.9;
        late += u32::from(is_late);
        last = now;
        let ahead = match card.played() {
            Ok(played) => f64::from(blocks) * period - played,
            Err(error) => break Err(error),
        };
        let mut done = 0;
        while done < frames as usize {
            let count = (frames as usize - done).min(block.get() as usize);
            let part = &mut sound[done * channels..(done + count) * channels];
            let (Ok(input), Ok(mut output)) = (
                InterleavedSlice::new(&[][..], 0, count),
                InterleavedSlice::new_mut(part, channels, count),
            ) else {
                break;
            };
            let info = BackendProcessInfo {
                frames: count,
                process_timestamp: Some(now),
                duration_since_stream_start: now - begun,
                input_stream_status: StreamStatus::empty(),
                output_stream_status: if is_late {
                    StreamStatus::OUTPUT_UNDERFLOW
                } else {
                    StreamStatus::empty()
                },
                dropped_frames: 0,
                // Раньше, чем доиграет нынешний буфер, новый не зазвучит.
                process_to_playback_delay: Some(Duration::from_secs_f64(ahead.max(period))),
            };
            processor.process(&input, &mut output, info);
            done += count;
        }
        if gain != 1.0 || target != 1.0 {
            // Громкость догоняет ручку плавно: ступенька щёлкала бы.
            let step = (target - gain) / frames as f32;
            for frame in sound.chunks_exact_mut(channels) {
                gain += step;
                for sample in frame {
                    *sample *= gain;
                }
            }
            gain = target;
        }
        if let Err(error) = card.write(|place| samples.write(&sound, place)) {
            break Err(error);
        }
        blocks = blocks.wrapping_add(1);
        if blocks.is_multiple_of(VOLUME_BLOCKS) {
            target = card.volume.gain().unwrap_or(target);
        }
    };
    // SAFETY: клиент ещё жив. Если устройство уже отключено, останавливать нечего.
    unsafe { card.client.Stop().ok() };
    info!("Быстрый режим закончен: буферов {blocks}, с опозданием {late}");
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_are_packed_for_the_card() {
        let sound = [0.0, 1.0, -1.0, 7.0];
        let mut long = [0; 16];
        Samples::Bits24.write(&sound, &mut long);
        let read = |bytes: &[u8]| i32::from_le_bytes(bytes.try_into().unwrap());
        let values: Vec<_> = long.chunks(4).map(read).collect();
        let top = 0x7FFF_FF00;
        assert_eq!(values, [0, top, -top, top], "громче предела не бывает");
        let mut short = [0; 8];
        Samples::Bits16.write(&sound, &mut short);
        assert_eq!(&short[2..6], [0xFF, 0x7F, 0x01, 0x80]);
        Samples::Bits32.write(&sound, &mut long);
        assert_eq!(read(&long[4..8]), i32::MAX);
    }

    #[test]
    fn system_volume_becomes_gain() {
        assert_eq!(gain(0.0), 1.0);
        assert!((gain(-20.0) - 0.1).abs() < 1e-6);
        assert!(gain(-96.0) < 1e-4);
        assert_eq!(gain(12.0), 1.0, "громче записи не делаем");
    }
}
