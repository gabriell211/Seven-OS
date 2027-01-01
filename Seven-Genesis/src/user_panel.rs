//! Administração local. Cada alteração exige o PIN da sessão ativa.
//! A confirmação de exclusão identifica a conta e inclui seus arquivos.
use super::Desktop;
use crate::{
    auth::Input,
    personal::{Change, DisplayName},
};
#[derive(Default, Clone, Copy)]
enum Flow {
    #[default]
    Browse,
    Permissions,
    Remove,
    Name,
    New,
    Repeat,
    Confirm,
}
#[derive(Default, Clone, Copy)]
enum Action {
    #[default]
    Create,
    Reset,
    Restore,
    Modify(Change),
}
impl Action {
    fn title(self) -> &'static str {
        match self {
            Self::Create => "Criar conta padrão",
            Self::Reset => "Alterar PIN",
            Self::Restore => "Restaurar como padrão",
            Self::Modify(Change::Archive) => "Arquivar conta e pastas",
            Self::Modify(Change::Role) => "Alterar acesso",
            Self::Modify(Change::Guest) => "Alterar modo convidado",
            Self::Modify(Change::Disable) => "Alterar estado da conta",
            Self::Modify(Change::Delete) => "Excluir conta e arquivos",
        }
    }
}
#[derive(Default)]
pub(super) struct Manager {
    pub(super) selected: usize,
    flow: Flow,
    action: Action,
    name: DisplayName,
    pos: usize,
    pin: Input,
    proof: Input,
}
impl Desktop {
    pub(super) fn folder_title(&self) -> &'static str {
        if self.user.has_homes() && !self.user.guest() {
            "Pastas pessoais"
        } else {
            "Pastas da sessão"
        }
    }
    pub(super) fn open_people(&mut self) {
        self.cfg.select(12);
        self.cfg.people.selected = self.user.current_user();
    }
    pub(super) fn people_list(&self) -> bool {
        matches!(self.cfg.people.flow, Flow::Browse)
    }
    pub(super) fn visible_users(&self) -> usize {
        if self.user.admin() {
            self.user.users()
        } else {
            1
        }
    }
    pub(super) fn visible_user(&self, idx: usize) -> usize {
        if self.user.admin() {
            idx
        } else {
            self.user.current_user()
        }
    }
    pub(super) fn account_action(&self, i: usize) -> Option<(&'static str, u8)> {
        let m = &self.cfg.people;
        let can_edit =
            self.user.admin() && m.selected != 0 && m.selected != self.user.current_user();
        match i {
            0 => Some(("Voltar", 27)),
            1 if can_edit && self.user.archived(m.selected) => Some(("Restaurar", b'p')),
            1 if (can_edit || m.selected == self.user.current_user()) && !self.user.guest() => {
                Some(("Alterar PIN", b'p'))
            }
            2 if can_edit => Some(("Acesso", b'a')),
            3 if self.user.admin() => Some(("+ Usuário", b'n')),
            _ => None,
        }
    }
    pub(super) fn user_rows(&self) -> [(&str, &str); 6] {
        let m = &self.cfg.people;
        let (name, role) = self.user.account(m.selected);
        let blank = ("", "");
        let status = (self.cfg.notice, "");
        let cancel = ("Cancelar", "Esc");
        match m.flow {
            Flow::Browse => [blank; 6],
            Flow::Remove => [
                (role, name),
                ("Arquivar e preservar pastas", "V"),
                ("Apagar conta e arquivos", "X"),
                cancel,
                blank,
                blank,
            ],
            Flow::Permissions if self.user.archived(m.selected) => [
                (role, name),
                blank,
                blank,
                blank,
                ("Apagar conta e arquivos", "X"),
                cancel,
            ],
            Flow::Permissions if role == "Desativada" => [
                (role, name),
                blank,
                blank,
                ("Reativar conta", "D"),
                ("Remover usuário", "X"),
                cancel,
            ],
            Flow::Permissions => [
                (role, name),
                (
                    if role == "Administrador" {
                        "Tornar padrão"
                    } else {
                        "Tornar administrador"
                    },
                    "A",
                ),
                (
                    if role == "Convidado" {
                        "Tornar padrão"
                    } else {
                        "Tornar convidado"
                    },
                    "V",
                ),
                (
                    if role == "Desativada" {
                        "Reativar conta"
                    } else {
                        "Desativar conta"
                    },
                    "D",
                ),
                ("Remover usuário", "X"),
                cancel,
            ],
            flow => {
                let target = if matches!(m.action, Action::Create) {
                    m.name.text()
                } else {
                    name
                };
                let mask = ["", "*", "**", "***", "****"];
                let field = match flow {
                    Flow::Name => ("Nome do usuário", m.name.text()),
                    Flow::New => ("Novo PIN de 4 dígitos", mask[m.pin.lengths()[0]]),
                    Flow::Repeat => ("Repita o novo PIN", mask[m.pin.lengths()[1]]),
                    _ => ("Seu PIN atual", mask[m.proof.lengths()[0]]),
                };
                [
                    (
                        m.action.title(),
                        if matches!(flow, Flow::Name) {
                            ""
                        } else {
                            target
                        },
                    ),
                    field,
                    if matches!(m.action, Action::Modify(Change::Delete)) {
                        ("Você perderá os dados desta conta.", "")
                    } else {
                        blank
                    },
                    (
                        if matches!(flow, Flow::Confirm) {
                            "Confirmar"
                        } else {
                            "Continuar"
                        },
                        "Enter",
                    ),
                    cancel,
                    status,
                ]
            }
        }
    }
    pub(super) fn people_click(&mut self, i: usize) {
        let key = match self.cfg.people.flow {
            Flow::Browse => return,
            Flow::Remove => [0, b'v', b'x', 27, 0, 0][i],
            Flow::Permissions => [0, b'a', b'v', b'd', b'x', 27][i],
            _ => [0, 0, 0, 13, 27, 0][i],
        };
        if key != 0 && !self.user_rows()[i].0.is_empty() {
            self.people_key(key);
        }
    }
    pub(super) fn people_key(&mut self, key: u8) {
        let m = &mut self.cfg.people;
        let i = m.selected;
        self.cfg.notice = "";
        if key == 27 {
            if matches!(m.flow, Flow::Browse) {
                self.cfg.select(10);
            } else {
                *m = Manager {
                    selected: i,
                    ..Default::default()
                };
            }
            return;
        }
        let next = matches!(key, 10 | 13 | 0x1c);
        let admin = self.user.admin();
        let other = admin && i != 0 && i != self.user.current_user();
        match m.flow {
            Flow::Browse => match key.to_ascii_lowercase() {
                b's' if admin => m.selected = (i + 1) % self.user.users(),
                b'n' if admin => {
                    m.action = Action::Create;
                    m.flow = Flow::Name;
                }
                b'p' if (other || i == self.user.current_user()) && !self.user.guest() => {
                    m.action = if self.user.archived(i) {
                        Action::Restore
                    } else {
                        Action::Reset
                    };
                    m.flow = Flow::New;
                }
                b'a' if other => m.flow = Flow::Permissions,
                b'n' | b'a' | b'p' | b's' => {
                    self.cfg.notice = "Acesso não permitido";
                    crate::log!("USUARIOS acesso recusado");
                }
                _ => {}
            },
            Flow::Permissions if other => {
                let op = match key.to_ascii_lowercase() {
                    b'a' => Change::Role,
                    b'v' => Change::Guest,
                    b'd' => Change::Disable,
                    b'x' if !self.user.archived(i) => {
                        m.flow = Flow::Remove;
                        return;
                    }
                    b'x' => Change::Delete,
                    _ => return,
                };
                m.action = Action::Modify(op);
                m.flow = Flow::Confirm;
            }
            Flow::Remove if other => {
                m.action = Action::Modify(match key.to_ascii_lowercase() {
                    b'v' => Change::Archive,
                    b'x' => Change::Delete,
                    _ => return,
                });
                m.flow = Flow::Confirm;
            }
            Flow::Permissions | Flow::Remove => self.open_people(),
            Flow::Name => {
                if !next {
                    m.name.edit(&mut m.pos, key);
                } else if m.name.trimmed().complete() {
                    m.flow = Flow::New;
                } else {
                    self.cfg.notice = "Informe um nome válido";
                }
            }
            Flow::New | Flow::Repeat => {
                let field = usize::from(matches!(m.flow, Flow::Repeat));
                if !next {
                    m.pin.edit(field, key);
                } else if m.pin.lengths()[field] != 4 {
                    self.cfg.notice = "Digite quatro números";
                } else if field == 0 {
                    m.flow = Flow::Repeat;
                } else if !m.pin.matches() {
                    m.pin.clear();
                    m.flow = Flow::New;
                    self.cfg.notice = "Os PINs não coincidem";
                } else {
                    m.flow = Flow::Confirm;
                }
            }
            Flow::Confirm => {
                if self.limit.waiting() {
                    self.cfg.notice = "Aguarde e tente novamente";
                    return;
                }
                if !next {
                    m.proof.edit(0, key);
                    return;
                }
                if m.proof.lengths()[0] != 4 {
                    self.cfg.notice = "Digite seu PIN atual";
                    return;
                }
                if !self
                    .user
                    .pin
                    .as_ref()
                    .is_some_and(|pin| m.proof.unlock(pin))
                {
                    self.limit.failed(super::ticks());
                    self.cfg.notice = "PIN incorreto";
                    crate::log!("USUARIOS PIN recusado");
                    return;
                }
                self.limit = Default::default();
                let mut selected = i;
                let result = match m.action {
                    Action::Modify(op) => self.user.change_user(i, op).map(|()| {
                        if matches!(op, Change::Delete) {
                            selected = self.user.current_user();
                        }
                    }),
                    action => m
                        .pin
                        .register(&self.user.disk_id, super::ticks())
                        .ok_or("PIN inválido")
                        .and_then(|pin| {
                            if matches!(action, Action::Create) {
                                self.user.add_user(m.name, pin).map(|id| selected = id)
                            } else {
                                self.user.replace_pin(i, pin)
                            }
                        }),
                };
                *m = Manager {
                    selected,
                    ..Default::default()
                };
                self.cfg.notice = match result {
                    Ok(()) => {
                        crate::log!("USUARIOS salvo");
                        "Alteração salva"
                    }
                    Err(message) => {
                        crate::log!("USUARIOS alteracao recusada");
                        message
                    }
                };
            }
        }
    }
}
