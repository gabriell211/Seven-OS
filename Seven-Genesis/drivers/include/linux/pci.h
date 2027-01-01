#pragma once
/* API de fonte do pequeno subconjunto que o Genesis fornece ao teste. */
struct pci_dev;
struct pci_device_id { unsigned vendor, device; };
struct pci_driver {
    const char *name;
    const struct pci_device_id *id_table;
    int (*probe)(struct pci_dev *, const struct pci_device_id *);
};
enum { EIO = 5, ENOMEM = 12, ENODEV = 19 };
#define PCI_DEVICE(v,d) .vendor = (v), .device = (d)
int pcim_enable_device(struct pci_dev *dev);
void *pcim_iomap(struct pci_dev *dev, int bar, unsigned long len);
#define module_pci_driver(drv)                                            \
    int genesis_bind_##drv(struct pci_dev *dev, unsigned v, unsigned d) { \
        const struct pci_device_id *id = (drv).id_table;                  \
        for (; id->vendor || id->device; ++id)                            \
            if (id->vendor == v && id->device == d)                       \
                return (drv).probe(dev, id);                              \
        return -ENODEV;                                                   \
    }
