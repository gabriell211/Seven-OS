//! Relógio da VM. Consulta o RTC apenas na CPU de inicialização.
//! As únicas escritas de E/S são no seletor CMOS, nunca nos dados.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Clock {
    time: [u8; 5],
    label: [u8; 32],
    len: u8,
}

const WEEK: [&str; 7] = [
    "Domingo",
    "Segunda-feira",
    "Terça-feira",
    "Quarta-feira",
    "Quinta-feira",
    "Sexta-feira",
    "Sábado",
];
const MONTH: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];

#[derive(Clone, Copy, PartialEq, Eq)]
struct Snapshot {
    mode: u8,
    second: u8,
    minute: u8,
    hour: u8,
    day: u8,
    month: u8,
    year: u8,
    century: u8,
}

// Os segundos pertencem à leitura do calendário e não ao estado visual.
struct Calendar {
    year: u32,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
}

fn month_lengths(year: u32) -> [u8; 12] {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    [
        31,
        28 + u8::from(leap),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ]
}

fn decode(raw: Snapshot) -> Option<Calendar> {
    if raw.mode & 0x80 != 0 {
        return None; // SET suspendeu as atualizações do calendário.
    }
    let decode = |n: u8| {
        if raw.mode & 4 != 0 {
            Some(n)
        } else if n >> 4 <= 9 && n & 15 <= 9 {
            Some((n >> 4) * 10 + (n & 15))
        } else {
            None
        }
    };
    let minute = decode(raw.minute)?;
    let mut hour = decode(raw.hour & 0x7f)?;
    let pm = raw.hour & 0x80 != 0;
    if raw.mode & 2 == 0 {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + if pm { 12 } else { 0 };
    } else if pm || hour > 23 {
        return None;
    }
    let second = decode(raw.second)?;
    if minute > 59 || second > 59 {
        return None;
    }
    let month = decode(raw.month)?;
    let day = decode(raw.day)?;
    let yy = decode(raw.year)?;
    // 0x32 é o registro de século destas VMs. Sem ele, adota-se 2000–2099.
    let century = match raw.century {
        0 | 0xff => 20,
        c => decode(c)?,
    };
    if !(1..=12).contains(&month) || yy > 99 || !(19..=99).contains(&century) {
        return None;
    }
    let year = u32::from(century) * 100 + u32::from(yy);
    let limit = month_lengths(year)[usize::from(month - 1)];
    if !(1..=limit).contains(&day) {
        return None;
    }

    Some(Calendar {
        year,
        month,
        day,
        hour,
        minute,
        second,
    })
}

fn seconds(raw: Snapshot) -> Option<u64> {
    let date = decode(raw)?;
    let years = date.year.checked_sub(1970)?;
    // Anos completos até 31 de dezembro do ano anterior.
    let leaps = |y: u32| y / 4 - y / 100 + y / 400;
    let previous_months: u32 = month_lengths(date.year)[..usize::from(date.month - 1)]
        .iter()
        .copied()
        .map(u32::from)
        .sum();
    let days = years * 365
        + (leaps(date.year - 1) - leaps(1969))
        + previous_months
        + u32::from(date.day - 1);
    Some(
        u64::from(days) * 86_400
            + u64::from(date.hour) * 3_600
            + u64::from(date.minute) * 60
            + u64::from(date.second),
    )
}

/// Segundos desde 1970-01-01 00:00:00 UTC, com o RTC da VM em UTC.
/// Recusa leituras inconsistentes, inválidas ou anteriores à época Unix.
pub fn unix_time() -> Option<u64> {
    rtc().and_then(seconds)
}

fn format(raw: Snapshot) -> Option<Clock> {
    let Calendar {
        year,
        month,
        day,
        hour,
        minute,
        ..
    } = decode(raw)?;
    let i = usize::from(month - 1);
    // Calendário gregoriano. Janeiro e fevereiro pertencem ao ano anterior
    // para o cálculo do dia da semana, sem depender da convenção do BIOS.
    let y = year - u32::from(month < 3);
    let offset = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][i];
    let weekday = (y + y / 4 - y / 100 + y / 400 + offset + u32::from(day)) % 7;
    let mut result = Clock {
        time: [
            b'0' + hour / 10,
            b'0' + hour % 10,
            b':',
            b'0' + minute / 10,
            b'0' + minute % 10,
        ],
        ..Clock::default()
    };
    let digits = [b'0' + day / 10, b'0' + day % 10];
    for part in [
        WEEK[weekday as usize].as_bytes(),
        b", ",
        &digits[usize::from(day < 10)..],
        b" de ",
        MONTH[i].as_bytes(),
    ] {
        let start = usize::from(result.len);
        result
            .label
            .get_mut(start..start + part.len())?
            .copy_from_slice(part);
        result.len += part.len() as u8;
    }
    Some(result)
}

const MAX_POLLS: usize = 512;
fn sample(mut read: impl FnMut(u8) -> u8) -> Option<Snapshot> {
    let mut previous = None;
    for _ in 0..MAX_POLLS {
        // UIP pode ficar ativo na virada do segundo. Não ler o registro C,
        // que reconheceria interrupções pendentes como efeito colateral.
        if read(0x0a) & 0x80 != 0 {
            previous = None;
            core::hint::spin_loop();
            continue;
        }
        if read(0x0d) & 0x80 == 0 {
            return None;
        }
        let snapshot = Snapshot {
            mode: read(0x0b),
            second: read(0),
            minute: read(2),
            hour: read(4),
            day: read(7),
            month: read(8),
            year: read(9),
            century: read(0x32),
        };
        if read(0x0a) & 0x80 != 0 {
            previous = None;
            continue;
        }
        if previous == Some(snapshot) {
            return Some(snapshot);
        }
        previous = Some(snapshot);
    }
    None
}

#[cfg(not(test))]
fn rtc() -> Option<Snapshot> {
    use crate::serial::{in8, out8};
    // Apenas este módulo usa o seletor. Preservar o bit NMI observado
    // em toda troca e restaurar o seletor inclusive quando sample falha.
    unsafe {
        let saved = in8(0x70);
        let result = sample(|register| {
            out8(0x70, (saved & 0x80) | register);
            in8(0x71)
        });
        out8(0x70, saved);
        result
    }
}

#[cfg(test)]
fn rtc() -> Option<Snapshot> {
    None
}

impl Clock {
    pub fn refresh(&mut self) -> bool {
        self.update(rtc().and_then(format))
    }

    fn update(&mut self, next: Option<Self>) -> bool {
        let old = *self;
        *self = next.unwrap_or_default();
        *self != old
    }

    pub fn hour(&self) -> &str {
        if self.len == 0 {
            ""
        } else {
            core::str::from_utf8(&self.time).unwrap_or("")
        }
    }
    pub fn date(&self) -> &str {
        core::str::from_utf8(&self.label[..self.len as usize]).unwrap_or("")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: Snapshot = Snapshot {
        mode: 2,
        hour: 0x23,
        minute: 0x59,
        second: 0x58,
        day: 0x30,
        month: 0x12,
        year: 0x26,
        century: 0x20,
    };

    #[test]
    fn epoca_unix_e_segundos_sem_redesenho() {
        let epoch = Snapshot {
            mode: 6,
            century: 19,
            year: 70,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
        };
        assert_eq!(seconds(epoch), Some(0));
        assert_eq!(seconds(Snapshot { year: 69, ..epoch }), None);
        assert_eq!(seconds(BASE), Some(1_798_675_198));
        let next = Snapshot {
            second: 0x59,
            ..BASE
        };
        assert_eq!(seconds(next), Some(1_798_675_199));
        assert!(format(BASE) == format(next));
        assert_eq!(
            seconds(Snapshot {
                second: 0x60,
                ..BASE
            }),
            None
        );
        assert_eq!(unix_time(), None); // O host de teste não acessa o RTC.
    }

    #[test]
    fn unix_bissextos_e_viradas_de_seculo() {
        let leap = Snapshot {
            mode: 0,
            century: 0x20,
            year: 0,
            month: 2,
            day: 0x29,
            hour: 0x92,
            minute: 0,
            second: 0,
        };
        assert_eq!(seconds(leap), Some(951_825_600));
        assert_eq!(
            seconds(Snapshot {
                century: 0x21,
                ..leap
            }),
            None
        );
        assert_eq!(
            seconds(Snapshot {
                century: 0x21,
                month: 3,
                day: 1,
                hour: 0x12,
                ..leap
            }),
            Some(4_107_542_400)
        );
        let end = Snapshot {
            year: 0x28,
            month: 2,
            day: 0x29,
            second: 0x59,
            ..BASE
        };
        assert_eq!(seconds(end), Some(1_835_481_599));
        assert_eq!(
            seconds(Snapshot {
                month: 3,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
                ..end
            }),
            Some(1_835_481_600)
        );
        assert_eq!(
            seconds(Snapshot {
                century: 0x99,
                year: 0x99,
                day: 0x31,
                second: 0x59,
                ..BASE
            }),
            Some(253_402_300_799)
        );
    }

    #[test]
    fn bcd_e_binario_meia_noite_e_meio_dia() {
        let c = format(BASE).unwrap();
        assert_eq!(c.hour(), "23:59");
        assert_eq!(c.date(), "Quarta-feira, 30 de dezembro");
        for (hour, expected) in [
            (0x12, "00:03"),
            (0x92, "12:03"),
            (0x81, "13:03"),
            (0x11, "11:03"),
        ] {
            assert_eq!(
                format(Snapshot {
                    hour,
                    minute: 3,
                    mode: 0,
                    ..BASE
                })
                .unwrap()
                .hour(),
                expected
            );
        }
        let binary = Snapshot {
            mode: 4,
            year: 24,
            century: 20,
            day: 29,
            month: 2,
            hour: 0x8b,
            minute: 53,
            second: 59,
        };
        let c = format(binary).unwrap();
        assert_eq!(c.hour(), "23:53");
        assert_eq!(c.date(), "Quinta-feira, 29 de fevereiro");
        assert_eq!(
            format(Snapshot {
                hour: 7,
                minute: 5,
                mode: 6,
                ..binary
            })
            .unwrap()
            .hour(),
            "07:05"
        );
    }

    #[test]
    fn calendario_confere_seculos_e_invalidos() {
        let leap = Snapshot {
            month: 2,
            day: 0x29,
            year: 0,
            ..BASE
        };
        assert_eq!(format(leap).unwrap().date(), "Terça-feira, 29 de fevereiro");
        for century in [0x19, 0x21] {
            assert!(format(Snapshot { century, ..leap }).is_none());
        }
        assert_eq!(
            format(Snapshot {
                day: 1,
                month: 3,
                year: 0x25,
                century: 0,
                ..BASE
            })
            .unwrap()
            .date(),
            "Sábado, 1 de março"
        );
        for bad in [
            Snapshot { hour: 0x24, ..BASE },
            Snapshot {
                minute: 0x5a,
                ..BASE
            },
            Snapshot {
                second: 0x60,
                ..BASE
            },
            Snapshot {
                day: 0x31,
                month: 4,
                ..BASE
            },
            Snapshot { month: 0, ..BASE },
            Snapshot { mode: 0x82, ..BASE },
            Snapshot {
                mode: 0,
                hour: 0,
                ..BASE
            },
            Snapshot {
                mode: 2,
                hour: 0x81,
                ..BASE
            },
        ] {
            assert!(format(bad).is_none());
        }
    }

    #[test]
    fn virada_de_dia_e_falhas_limitadas() {
        let mut round = 0;
        let now = sample(|reg| {
            let next = round >= 1;
            match reg {
                0x0a => 0,
                0x0d => 128,
                0x0b => 6,
                0 | 2 => {
                    if next {
                        0
                    } else {
                        59
                    }
                }
                4 => {
                    if next {
                        0
                    } else {
                        23
                    }
                }
                7 => {
                    if next {
                        1
                    } else {
                        31
                    }
                }
                8 => {
                    if next {
                        1
                    } else {
                        12
                    }
                }
                9 => {
                    if next {
                        27
                    } else {
                        26
                    }
                }
                0x32 => {
                    round += 1;
                    20
                }
                _ => panic!(),
            }
        })
        .and_then(format)
        .unwrap();
        assert_eq!(round, 3);
        assert_eq!(now.hour(), "00:00");
        assert_eq!(now.date(), "Sexta-feira, 1 de janeiro");
        let mut busy = 0;
        assert!(sample(|_| {
            busy += 1;
            0xff
        })
        .is_none());
        assert_eq!(busy, MAX_POLLS);
        assert!(sample(|_| 0).is_none());
    }

    #[test]
    fn muda_apenas_data_minuto_ou_validade() {
        let mut clock = Clock::default();
        assert_eq!((clock.hour(), clock.date()), ("", ""));
        assert!(clock.update(format(BASE)));
        assert!(!clock.update(format(Snapshot {
            second: 0x59,
            ..BASE
        })));
        assert!(clock.update(format(Snapshot {
            minute: 0x58,
            ..BASE
        })));
        assert!(clock.update(format(Snapshot { day: 0x31, ..BASE })));
        assert!(clock.refresh());
        assert_eq!((clock.hour(), clock.date()), ("", ""));
        assert!(!clock.refresh());
    }
}
