//! Imagens e glifos compactados no executável lido pelo firmware. Os arquivos
//! são internos à compilação e publicados somente depois da conferência.
#[cfg(not(test))]
use core::sync::atomic::{AtomicPtr, Ordering};
struct Asset {
    packed: &'static [u8],
    length: usize,
    #[cfg(not(test))]
    address: AtomicPtr<u8>,
}
impl Asset {
    fn decode(&self, buf: &mut [u8]) -> bool {
        if buf.len() != self.length || self.packed.len() < 4 {
            return false;
        }
        crate::deflate::inflate(&self.packed[4..], buf).is_ok()
            && crate::sevendroid::crc32(buf).to_le_bytes() == self.packed[..4]
    }
    #[cfg(not(test))]
    fn publish(&'static self) {
        let allocation = crate::memory::dma_alloc(self.length).expect("memória gráfica");
        // O alocador do núcleo só entrega páginas novas e nunca as recicla.
        // Nenhum dispositivo recebe essas páginas. O empréstimo exclusivo
        // acaba antes da publicação da referência imutável.
        let buf = unsafe { core::slice::from_raw_parts_mut(allocation.ptr(), self.length) };
        assert!(self.decode(buf), "recurso gráfico inconsistente");
        assert!(self
            .address
            .compare_exchange(
                core::ptr::null_mut(),
                allocation.ptr(),
                Ordering::Release,
                Ordering::Relaxed
            )
            .is_ok());
    }
    #[cfg(not(test))]
    fn pixels(&'static self) -> &'static [u8] {
        let addr = self.address.load(Ordering::Acquire);
        assert!(!addr.is_null(), "recurso gráfico não iniciado");
        // publish fixou o endereço e confirmou o comprimento antes do Release.
        unsafe { core::slice::from_raw_parts(addr, self.length) }
    }
}

macro_rules! sheet {
    ($($name:ident => $file:literal),+ $(,)?)=>{
        $(
            static $name:Asset=Asset{
                length:include_bytes!(concat!("../assets/",$file,".bin")).len(),
                packed:include_bytes!(concat!(env!("OUT_DIR"),"/",$file,".deflate")),
                #[cfg(not(test))]
                address:AtomicPtr::new(core::ptr::null_mut()),
            };
        )+
        #[cfg(not(test))]
        pub fn init(){ $($name.publish();)+ }
        #[test]
        fn restaura_todos_os_pixels_e_rejeita_truncamento(){
            $(
                let original=include_bytes!(concat!("../assets/",$file,".bin"));
                let mut bytes=vec![0;original.len()];
                assert!($name.decode(&mut bytes));
                assert_eq!(&bytes[..],&original[..]);
                let damaged=Asset{packed:&$name.packed[..$name.packed.len()-1],length:$name.length};
                assert!(!damaged.decode(&mut bytes));
            )+
        }
    };
}
sheet!(ICONS=>"icones",ORBIT=>"orbit",LOGO=>"prisma",TYPE=>"titulos",LETTERS=>"letras",CLOCK=>"hora");

#[cfg(not(test))]
mod public {
    macro_rules! expose {
        ($name:ident,$item:ident) => {
            pub fn $name() -> &'static [u8] {
                super::$item.pixels()
            }
        };
    }
    expose!(icons, ICONS);
    expose!(orbit, ORBIT);
    expose!(logo, LOGO);
    expose!(headings, TYPE);
    expose!(letters, LETTERS);
    expose!(clock, CLOCK);
}
#[cfg(not(test))]
pub use public::*;
