//! Куда идёт звук и как быстро: устройство системы или другое, обычный режим или быстрый.
//! Выбор не запоминается: при новом запуске снова обычный режим и то, что выбрано в системе.

use bevy::prelude::*;
use bevy_seedling::firewheel::cpal::{DeviceId, cpal};
use cpal::traits::{DeviceTrait, HostTrait};

use super::stream::Choice;

/// Чего игрок попросил.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    NextDevice,
    SwitchSpeed,
    /// Прежнее устройство пропало, открыть его же или то, что осталось.
    Again,
}

/// Быстрый режим: играет один, буфер короткий.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fast {
    #[default]
    Off,
    On,
    /// Игрок просит, но устройство не умеет или занято.
    Refused,
}

#[derive(Resource, Default)]
pub struct Output {
    /// Имя устройства. Пусто — то, что выбрано в системе.
    name: Option<String>,
    device: Option<DeviceId>,
    fast: Fast,
    request: Option<Request>,
    /// Все устройства с именами, какими их застал последний вопрос.
    found: Vec<(DeviceId, String)>,
}

impl Output {
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or("Системное")
    }

    pub fn fast(&self) -> Fast {
        self.fast
    }

    /// Просит следующее устройство по кругу.
    pub fn ask_next(&mut self) {
        self.request = Some(Request::NextDevice);
    }

    /// Просит включить или выключить быстрый режим.
    pub fn switch_speed(&mut self) {
        self.request = Some(Request::SwitchSpeed);
    }

    pub(super) fn ask_again(&mut self) {
        self.request = Some(Request::Again);
    }

    pub(super) fn is_asked(&self) -> bool {
        self.request.is_some()
    }

    /// Что открывать, от самого желанного. Последним всегда стоит обычный звук системы.
    pub(super) fn take_choices(&mut self) -> Vec<Choice> {
        let request = self.request.take();
        if request == Some(Request::NextDevice) {
            self.found = devices();
        }
        self.choices(request)
    }

    fn choices(&mut self, request: Option<Request>) -> Vec<Choice> {
        if request == Some(Request::SwitchSpeed) {
            self.fast = match self.fast {
                Fast::Off => Fast::On,
                Fast::On | Fast::Refused => Fast::Off,
            };
        }
        let devices = if request == Some(Request::NextDevice) {
            let ids: Vec<_> = self.found.iter().map(|(id, _)| id.clone()).collect();
            after(self.device.as_ref(), &ids)
        } else {
            vec![self.device.clone(), None]
        };
        let modes: &[bool] = if self.fast == Fast::Off {
            &[false]
        } else {
            &[true, false]
        };
        let mut choices: Vec<Choice> = Vec::new();
        for device in devices {
            for &is_exclusive in modes {
                let choice = Choice {
                    device: device.clone(),
                    is_exclusive,
                };
                if !choices.contains(&choice) {
                    choices.push(choice);
                }
            }
        }
        choices
    }

    /// Открылось это. `None` — не открылось ничего, и звука нет.
    pub(super) fn opened(&mut self, choice: Option<Choice>) {
        let is_exclusive = choice.as_ref().is_some_and(|choice| choice.is_exclusive);
        if self.fast != Fast::Off {
            self.fast = if is_exclusive {
                Fast::On
            } else {
                Fast::Refused
            };
        }
        self.device = choice.and_then(|choice| choice.device);
        let known = self
            .found
            .iter()
            .find(|(id, _)| Some(id) == self.device.as_ref());
        self.name = known.map(|(_, name)| name.clone());
    }
}

/// Все устройства, кроме выбранного в системе: оно и так есть в круге. Виртуальные — в конце.
fn devices() -> Vec<(DeviceId, String)> {
    let host = cpal::default_host();
    let usual = host.default_output_device().and_then(|one| one.id().ok());
    let Ok(devices) = host.output_devices() else {
        return Vec::new();
    };
    let mut found: Vec<(DeviceId, String)> = devices
        .filter_map(|device| {
            let name = device.description().ok()?.name().to_string();
            Some((device.id().ok()?, name))
        })
        .filter(|(id, _)| Some(id) != usual.as_ref())
        .collect();
    found.sort_by_key(|(_, name)| is_virtual(name));
    found
}

/// В виртуальных устройствах ничего не слышно.
fn is_virtual(name: &str) -> bool {
    let name = name.to_lowercase();
    ["virtual", "cable"].iter().any(|word| name.contains(word))
}

/// Что идёт по кругу после `now`. `None` — устройство системы, с него круг начинается.
fn after<T: Clone + PartialEq>(now: Option<&T>, all: &[T]) -> Vec<Option<T>> {
    let place = now.and_then(|now| all.iter().position(|one| one == now));
    let next = place.map_or(0, |place| place + 1);
    let rest = all[next..].iter().cloned().map(Some);
    rest.chain([None]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_go_around_and_return_to_the_usual_one() {
        let all = ["колонки", "наушники"];
        let first = |now: Option<&&'static str>| after(now, &all)[0];
        assert_eq!(first(None), Some("колонки"));
        assert_eq!(first(Some(&"колонки")), Some("наушники"));
        assert_eq!(first(Some(&"наушники")), None);
        // Устройство отключили: круг начинается сначала.
        assert_eq!(first(Some(&"пропало")), Some("колонки"));
        assert_eq!(after::<u8>(None, &[]), [None]);
        assert!(is_virtual("CABLE In 16 Ch") && !is_virtual("Speakers (Realtek)"));
    }

    fn usual(is_exclusive: bool) -> Choice {
        Choice {
            device: None,
            is_exclusive,
        }
    }

    #[test]
    fn fast_mode_falls_back_to_the_ordinary_sound() {
        let mut output = Output::default();
        let choices = output.choices(Some(Request::SwitchSpeed));
        assert_eq!(choices, [usual(true), usual(false)]);
        output.opened(Some(usual(true)));
        assert_eq!(output.fast(), Fast::On);

        // Устройство пропало, а новое быстро не умеет: звук остаётся, желание тоже.
        assert_eq!(output.choices(Some(Request::Again)), choices);
        output.opened(Some(usual(false)));
        assert_eq!(output.fast(), Fast::Refused);
        assert!(output.choices(Some(Request::NextDevice))[0].is_exclusive);

        assert_eq!(output.choices(Some(Request::SwitchSpeed)), [usual(false)]);
        output.opened(Some(usual(false)));
        assert_eq!(output.fast(), Fast::Off);
    }

    #[test]
    fn silence_does_not_pretend_to_be_fast() {
        let mut output = Output::default();
        output.choices(Some(Request::SwitchSpeed));
        output.opened(None);
        assert_eq!(output.fast(), Fast::Refused);
    }
}
