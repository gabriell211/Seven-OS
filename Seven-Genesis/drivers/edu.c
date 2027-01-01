/* SPDX-License-Identifier: MIT OR GPL-2.0-only */
/* Teste próprio de portabilidade para a placa educativa EDU do QEMU. */
#include <linux/module.h>
#include <linux/pci.h>
#include <linux/io.h>

static int edu_probe(struct pci_dev *dev, const struct pci_device_id *id)
{
    const u32 pattern = 0x37525553;
    u32 __iomem *regs;
    int rc;

    if (id->vendor != 0x1234 || id->device != 0x11e8)
        return -ENODEV;
    rc = pcim_enable_device(dev);
    if (rc)
        return rc;

    regs = pcim_iomap(dev, 0, 8);
    if (!regs)
        return -ENOMEM;
    if ((readl(regs) & 0xff) != 0xed)
        return -ENODEV;
    writel(pattern, regs + 1);
    return readl(regs + 1) == ~pattern ? 0 : -EIO;
}

static const struct pci_device_id edu_ids[] = {
    { PCI_DEVICE(0x1234, 0x11e8) },
    { }
};
MODULE_DEVICE_TABLE(pci, edu_ids);

static struct pci_driver seven_edu = {
    .name = "seven_edu",
    .id_table = edu_ids,
    .probe = edu_probe,
};
module_pci_driver(seven_edu);
MODULE_LICENSE("Dual MIT/GPL");
MODULE_DESCRIPTION("Seven Genesis - QEMU EDU");
