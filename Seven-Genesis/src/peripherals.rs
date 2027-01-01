//! Ações compartilhadas pelo teclado, pelo painel e pelo app Notas.
#![forbid(unsafe_code)]
use super::*;
impl Desktop {
    pub(super) fn prepare_print(&mut self) {
        if self.office.waiting {
            return;
        }
        self.office.notice = if self.user.note.string().trim().is_empty() {
            "Escreva uma nota"
        } else if self.office.printer().is_none() {
            "Sem impressora · F6, 3, P"
        } else {
            self.office.confirm = true;
            if self.office.primary != 0 {
                "IPP sem TLS · Esc cancela"
            } else {
                "LPT1 · Esc cancela"
            }
        };
    }
    pub(super) fn send_note(&mut self) {
        if !core::mem::take(&mut self.office.confirm) || self.office.waiting {
            return;
        }
        if self.office.primary != 0 {
            self.device_job(true);
        } else if self.office.local {
            #[cfg(not(test))]
            {
                self.office.active = 0;
                self.office.finish(crate::office::local(
                    self.user.note.string(),
                    self.office.devices[0].letter,
                ));
            }
        }
    }
    fn device_job(&mut self, print: bool) {
        if self.office.waiting {
            return;
        }
        let slot = if print {
            self.office.primary
        } else {
            self.office.selected
        };
        self.office.active = slot;
        let Some(ip) = self.office.devices[slot].ip else {
            self.office.notice = "Adicione o IP";
            return;
        };
        #[cfg(not(test))]
        if let Some(net) = &mut self.network {
            let text = print.then(|| self.user.note.string());
            match net.device(ip, text, self.office.devices[slot].letter) {
                Ok(()) => {
                    self.office.waiting = true;
                    self.office.notice = if print {
                        "Enviando…"
                    } else {
                        "Digitalizando…"
                    };
                    if !print {
                        self.office.preview = None;
                    }
                }
                Err(e) => self.office.finish(e),
            }
            return;
        }
        let _ = (print, ip);
        self.office.finish("Sem rede");
    }
    pub(super) fn peripheral_key(&mut self, k: u8) -> bool {
        let panel = self.cfg.page;
        let d = &mut self.office;
        if panel == 14 && d.editing {
            match k {
                27 => {
                    d.editing = false;
                    d.notice = "";
                }
                13 | 10 => d.set_address(),
                8 | 127 | b'0'..=b'9' | b'.' => {
                    d.address.push(k);
                    d.notice = "";
                }
                _ => {}
            }
            return true;
        }
        if panel == 16 && d.removing {
            if matches!(k, 10 | 13) {
                d.remove();
                self.cfg.select(14);
            } else {
                d.removing = false;
                d.notice = "";
            }
            return true;
        }
        if d.waiting && panel == 14 && k == b'a' {
            return true;
        }
        match (panel, k.to_ascii_lowercase()) {
            (14, 27 | 8) => self.cfg.select(3),
            (16, 27 | 8) => {
                d.removing = false;
                d.notice = "";
                self.cfg.select(14);
            }
            (15, 27 | 8) => {
                d.preview = None;
                self.cfg.select(16);
            }
            (_, b'x') if d.waiting => {
                #[cfg(not(test))]
                if let Some(client) = &mut self.network {
                    client.cancel();
                }
                d.finish("Conexão encerrada");
            }
            (_, _) if d.waiting => return true,
            (14, b'a') => {
                d.address = Default::default();
                d.editing = true;
                d.notice = "Enter para adicionar";
            }
            (14, b'1'..=b'5') => {
                let slot = d.list().nth((k - b'1') as usize);
                if let Some(i) = slot {
                    d.selected = i;
                    d.preview = None;
                    d.removing = false;
                    d.notice = "";
                    self.cfg.select(16);
                }
            }
            (16, b'r') if d.selected != 0 => {
                d.removing = true;
                d.notice = "Enter confirma · Esc cancela";
            }
            (16, b'p') if d.devices[d.selected].prints() => {
                d.primary = d.selected;
                d.notice = "Impressora padrão";
            }
            (16, b't') if d.devices[d.selected].prints() => {
                d.devices[d.selected].letter ^= true;
                d.notice = "Papel alterado";
            }
            (16, b'm') if d.selected != 0 => {
                d.cycle_kind();
                d.notice = "Tipo alterado";
            }
            (16, b's') if d.devices[d.selected].scans() => {
                d.notice = "";
                self.cfg.select(15);
            }
            (15, b'd' | 10 | 13) => self.device_job(false),
            (15, b'x') => {
                d.preview = None;
                d.notice = "Prévia removida";
            }
            _ => return false,
        }
        true
    }
}
