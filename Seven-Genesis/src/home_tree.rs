//! Formato estável e limitado da árvore, independente do layout Rust.
//! Não gravar dados esquecidos de um arquivo encurtado ou removido.
use super::*;
use alloc::vec::Vec;
const SLOT: usize = NAME + SIZE + 2;
const BODY: usize = (NODES - 1) * SLOT;
impl RamFs {
    pub fn snapshot(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(BODY + 1 + 2 * TRASH_CAP + PATH_SIZE);
        for node in &self.nodes[1..] {
            let mut buf = [0; SLOT];
            buf[0] = node.parent;
            if node.parent != FREE {
                buf[1] = node.len;
                buf[2..2 + NAME].copy_from_slice(&node.name);
                if !node.is_dir() {
                    let n = node.len as usize;
                    buf[2 + NAME..2 + NAME + n].copy_from_slice(&node.data[..n]);
                }
            }
            out.extend_from_slice(&buf);
        }
        out.push(self.count as u8);
        for item in &self.removed[..self.count] {
            out.extend_from_slice(&[item.node, item.path_len]);
        }
        out.extend_from_slice(&self.origins[..self.origin_offset(self.count)]);
        out
    }
    pub fn from_snapshot(data: &[u8]) -> Option<Self> {
        let (nodes, tail) = data.split_at_checked(BODY)?;
        let mut fs = Self::new();
        for (n, bytes) in fs.nodes[1..].iter_mut().zip(nodes.as_chunks::<SLOT>().0) {
            if bytes[0] == FREE {
                continue;
            }
            n.parent = bytes[0];
            n.len = bytes[1];
            n.name.copy_from_slice(&bytes[2..2 + NAME]);
            n.data.copy_from_slice(&bytes[2 + NAME..]);
            core::str::from_utf8(&n.name).ok()?;
            if !n.is_dir() {
                let text = core::str::from_utf8(n.data.get(..n.len as usize)?).ok()?;
                if !text
                    .chars()
                    .all(|c| matches!(c,' '..='~'|'\u{a0}'..='ÿ'|'\n'))
                {
                    return None;
                }
            }
        }
        fs.count = *tail.first()? as usize;
        if fs.count > TRASH_CAP {
            return None;
        }
        let (items, paths) = tail[1..].split_at_checked(fs.count * 2)?;
        if paths.len() > PATH_SIZE {
            return None;
        }
        let mut seen = [false; NODES];
        let mut pos = 0;
        for (i, pair) in items.as_chunks::<2>().0.iter().enumerate() {
            let idx = pair[0] as usize;
            let node = fs.nodes.get(idx)?;
            if node.parent != TRASHED || node.is_dir() || seen[idx] {
                return None;
            }
            seen[idx] = true;
            let end = pos + pair[1] as usize;
            let path = core::str::from_utf8(paths.get(pos..end)?).ok()?;
            if !path.starts_with('/') || path.chars().any(char::is_control) {
                return None;
            }
            pos = end;
            fs.removed[i] = Removed {
                node: pair[0],
                path_len: pair[1],
            };
        }
        if pos != paths.len() {
            return None;
        }
        fs.origins[..pos].copy_from_slice(paths);
        for (i, n) in fs.nodes.iter().enumerate().skip(1) {
            if n.parent == FREE {
                continue;
            }
            if n.name().contains('/') || fs.target(n.name()).is_err() {
                return None;
            }
            if n.parent == TRASHED {
                if !seen[i] {
                    return None;
                }
                continue;
            }
            if fs.child(n.parent as usize, n.name()) != Some(i) {
                return None;
            }
            let mut parent = n.parent as usize;
            for _ in 0..NODES {
                if parent == 0 {
                    break;
                }
                let dir = fs.nodes.get(parent)?;
                if !dir.is_dir() {
                    return None;
                }
                parent = dir.parent as usize;
            }
            if parent != 0 {
                return None;
            }
        }
        fs.prepared = true;
        (fs.snapshot() == data).then_some(fs)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arvores_e_lixeira() {
        let mut fs = RamFs::new();
        fs.mkdir_in("/", "Documentos").unwrap();
        fs.write("/Documentos/ação", "original", false).unwrap();
        fs.remove_file(2).unwrap();
        let mut data = fs.snapshot();
        let mut restored = RamFs::from_snapshot(&data).unwrap();
        restored.restore_file(0).unwrap();
        assert_eq!(restored.read_local("/Documentos/ação"), Some("original"));
        assert!(RamFs::from_snapshot(&data[..data.len() - 1]).is_none());
        data[0] = 1;
        assert!(RamFs::from_snapshot(&data).is_none());
        data[0] = 90;
        assert!(RamFs::from_snapshot(&data).is_none());
    }
}
