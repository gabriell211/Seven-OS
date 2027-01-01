#pragma once
typedef unsigned int u32;
#define __iomem
/* x86-64, BAR de MMIO UC, acessos alinhados a 32 bits. */
static inline u32 readl(const volatile void *reg) {
    u32 val = *(const volatile u32 *)reg;
    __asm__ volatile ("" : : : "memory");
    return val;
}
static inline void writel(u32 val, volatile void *reg) {
    __asm__ volatile ("" : : : "memory");
    *(volatile u32 *)reg = val;
}
