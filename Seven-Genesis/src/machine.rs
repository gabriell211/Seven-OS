//! Um único proprietário físico da fila VirtIO. O leitor recebe apenas a
//! interface Disk. As preferências passam pelo protocolo restrito do Store.
#![forbid(unsafe_code)]
use crate::{
    store::Store,
    zfs::{Disk, Result},
};
use alloc::rc::Rc;
use core::cell::{RefCell, RefMut};

#[derive(Clone)]
pub struct Device(Rc<RefCell<Store>>);

impl Device {
    pub fn new(store: Store) -> Self {
        Self(Rc::new(RefCell::new(store)))
    }
    fn exclusive(&self) -> Result<RefMut<'_, Store>> {
        self.0.try_borrow_mut().map_err(|_| "Disco ocupado")
    }
    pub fn available(&self) -> bool {
        self.exclusive().is_ok_and(|mut dev| dev.setup_available())
    }
    pub fn homes(&self) -> Result<Option<crate::store::Snapshot>> {
        self.exclusive()?.homes_read()
    }
    pub fn save_homes(&self, generation: u64, data: &[u8]) -> Result<u64> {
        self.exclusive()?.homes_write(generation, data)
    }
    pub fn read_preferences(
        &self,
        bytes: &mut [u8; crate::personal::PREFS_SIZE],
    ) -> Result<(usize, bool)> {
        self.exclusive()?.setup_read(bytes)
    }
    pub fn write_preferences(&self, bytes: &[u8; crate::personal::PREFS_SIZE]) -> Result<()> {
        self.exclusive()?.setup_write(bytes)
    }
}
impl Disk for Device {
    fn sectors(&self) -> u64 {
        self.0.try_borrow().map_or(0, |dev| dev.sectors())
    }
    fn read(&mut self, lba: u64, dst: &mut [u8; 512]) -> Result<()> {
        self.exclusive()?.read(lba, dst)
    }
    fn read_run(&mut self, lba: u64, dst: &mut [[u8; 512]]) -> Result<()> {
        self.exclusive()?.read_run(lba, dst)
    }
}
