################################################################################
#
# waydroid
#
################################################################################

WAYDROID_VERSION = 1.6.3
WAYDROID_SITE = $(call github,waydroid,waydroid,$(WAYDROID_VERSION))
WAYDROID_LICENSE = GPL-3.0+
WAYDROID_LICENSE_FILES = LICENSE
WAYDROID_DEPENDENCIES = dbus-python dnsmasq getent iproute2 iptables lxc \
	python3 python-gbinder python-gobject util-linux

# Install the runtime without the upstream APK handler, application menu,
# updater UI or privileged initializer. Seven Android owns those entry points.
define WAYDROID_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/waydroid.py $(TARGET_DIR)/usr/lib/waydroid/waydroid.py
	$(SED) '1s|^#!.*|#!/usr/bin/python3|' $(TARGET_DIR)/usr/lib/waydroid/waydroid.py
	mkdir -p $(TARGET_DIR)/usr/bin
	ln -sf ../lib/waydroid/waydroid.py $(TARGET_DIR)/usr/bin/waydroid
	cp -a $(@D)/tools $(TARGET_DIR)/usr/lib/waydroid/
	mkdir -p $(TARGET_DIR)/usr/lib/waydroid/data
	cp -a $(@D)/data/configs $(@D)/data/scripts $(TARGET_DIR)/usr/lib/waydroid/data/
	# Keep Seven Guard first when the container starts or restarts.
	$(SED) 's/ -I INPUT / -A INPUT /g; s/ -I FORWARD / -A FORWARD /g' $(TARGET_DIR)/usr/lib/waydroid/data/scripts/waydroid-net.sh
	$(INSTALL) -D -m 0644 $(@D)/data/AppIcon.png \
		$(TARGET_DIR)/usr/share/icons/hicolor/512x512/apps/waydroid.png
	$(INSTALL) -D -m 0644 $(WAYDROID_PKGDIR)/id.waydro.Container.conf \
		$(TARGET_DIR)/usr/share/dbus-1/system.d/id.waydro.Container.conf
	$(INSTALL) -D -m 0644 $(WAYDROID_PKGDIR)/id.waydro.Container.service \
		$(TARGET_DIR)/usr/share/dbus-1/system-services/id.waydro.Container.service
endef

define WAYDROID_INSTALL_INIT_SYSTEMD
	$(INSTALL) -D -m 0644 $(WAYDROID_PKGDIR)/waydroid-container.service \
		$(TARGET_DIR)/usr/lib/systemd/system/waydroid-container.service
endef

$(eval $(generic-package))
