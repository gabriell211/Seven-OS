#!/usr/bin/python3
"""Test the actual decision and placement fragment from the patched loader."""
import pathlib
import subprocess
import sys
src = pathlib.Path(sys.argv[1])
text = (src / "grub-core/loader/i386/linux.c").read_text()
start = text.index("  aligned_size = ALIGN_UP (size, 4096);", text.index("grub_cmd_initrd ("))
end = text.index('  grub_dprintf ("linux",', start)
fragment = text[start:end]
fallback = next(x for x in (src/"include/grub/i386/linux.h").read_text().splitlines()
                if x.startswith("#define GRUB_LINUX_INITRD_MAX_ADDRESS"))
test = r"""
#include <stdio.h>
#include <stdint.h>
#include <assert.h>
#define grub_le_to_cpu16(x) (x)
#define grub_le_to_cpu32(x) (x)
#define ALIGN_UP(x, a) (((x) + ((a) - 1)) & ~((a) - 1))
#define grub_error(...) ((void)0)
typedef uint32_t grub_addr_t;
""" + fallback + r"""
static uint32_t addr_at(uint16_t version, uint32_t limit, uint32_t size, uint32_t mem) {
  struct { uint16_t version; uint32_t initrd_addr_max; } linux_params = {version, limit};
  grub_addr_t addr_min, addr_max, addr, linux_mem_size = mem;
  uint32_t aligned_size, prot_mode_target = 0x100000, prot_init_space = 64 << 20;
""" + fragment + r"""
  if (addr < addr_min) goto fail;
  return addr;
fail:
  return 0;
}
int main(void) {
  const uint32_t n = 1036330073;
  const uint32_t max = 0x7fffffff;
  const uint32_t pos = addr_at(0x020f, max, n, 0);
  assert(pos == ((max - 0x10000 - ALIGN_UP(n,4096)) & ~4095U));
  assert(pos > 0 && (uint64_t)pos + n <= max);
  assert(addr_at(0x0203, UINT32_MAX, n, 0) == pos);
  assert(addr_at(0x0202, max, n, 0) == 0);
  assert(addr_at(0x0202, 1, 1<<20, 0) == 0x37eef000);
  assert(addr_at(0x0203, 0x37ffffff, n, 0) == 0);
  assert(addr_at(0x020f, max, n, 0x37ffffff) == 0);
  assert(addr_at(0x020f, 1, n, 0) == 0);
  assert(addr_at(0x020f, max, UINT32_MAX, 0) == 0);
  printf("OK protocolo 2.03+, limite de 2 GiB, initrd %u, endereço máximo de início 0x%08x\n", n, pos);
  puts("OK protocolo anterior, limite do kernel menor, mem=, subtração e alinhamento");
}
"""
subprocess.run(["gcc","-O2","-std=c99","-Werror","-Wall","-x","c","-","-o","test-limits"],input=test.encode(),check=True)
subprocess.run(["./test-limits"],check=True)
