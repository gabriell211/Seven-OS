################################################################################
#
# seven-system-tools
#
################################################################################

SEVEN_SYSTEM_TOOLS_VERSION = 0.1.0
SEVEN_SYSTEM_TOOLS_SITE = $(BR2_EXTERNAL_SEVEN_PATH)/package/seven-system-tools/files
SEVEN_SYSTEM_TOOLS_SITE_METHOD = local
SEVEN_SYSTEM_TOOLS_LICENSE = MIT
SEVEN_SYSTEM_TOOLS_LICENSE_FILES = LICENSE
SEVEN_SYSTEM_TOOLS_DEPENDENCIES = iptables python3 dbus-python python-gobject

define SEVEN_SYSTEM_TOOLS_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/seven-guard $(TARGET_DIR)/usr/bin/seven-guard
	$(INSTALL) -D -m 0755 $(@D)/seven-guard-run $(TARGET_DIR)/usr/bin/seven-guard-run
	$(INSTALL) -D -m 0644 $(@D)/org.seven.Guard.conf $(TARGET_DIR)/usr/share/dbus-1/system.d/org.seven.Guard.conf
	$(INSTALL) -D -m 0644 $(@D)/seven-guard-network.conf $(TARGET_DIR)/usr/lib/systemd/system/NetworkManager.service.d/20-seven-guard.conf
	$(INSTALL) -D -m 0755 $(@D)/seven-guard-dispatch $(TARGET_DIR)/usr/lib/NetworkManager/dispatcher.d/pre-up.d/10-seven-guard
	$(INSTALL) -D -m 0755 $(@D)/seven-guard-dispatch $(TARGET_DIR)/usr/lib/NetworkManager/dispatcher.d/pre-down.d/10-seven-guard
	$(INSTALL) -D -m 0755 $(@D)/seven-doctor 		$(TARGET_DIR)/usr/bin/seven-doctor
	$(INSTALL) -D -m 0755 $(@D)/seven-recovery 		$(TARGET_DIR)/usr/bin/seven-recovery
	$(INSTALL) -D -m 0755 $(@D)/seven-install 		$(TARGET_DIR)/usr/bin/seven-install
	$(INSTALL) -D -m 0755 $(@D)/seven-image-install 		$(TARGET_DIR)/usr/bin/seven-image-install
	$(INSTALL) -D -m 0755 $(@D)/seven-image-verify 		$(TARGET_DIR)/usr/bin/seven-image-verify
	$(INSTALL) -D -m 0755 $(@D)/seven-terminal 		$(TARGET_DIR)/usr/bin/seven-terminal
	$(INSTALL) -D -m 0644 $(@D)/foot.ini 		$(TARGET_DIR)/etc/foot/foot.ini
endef

define SEVEN_SYSTEM_TOOLS_INSTALL_INIT_SYSTEMD
	$(INSTALL) -D -m 0644 $(@D)/seven-guard.service $(TARGET_DIR)/usr/lib/systemd/system/seven-guard.service
	$(INSTALL) -D -m 0644 $(@D)/seven-guard-control.service $(TARGET_DIR)/usr/lib/systemd/system/seven-guard-control.service
	$(INSTALL) -D -m 0644 $(@D)/seven-guard-watch.service $(TARGET_DIR)/usr/lib/systemd/system/seven-guard-watch.service
	mkdir -p $(TARGET_DIR)/etc/systemd/system/multi-user.target.wants
	ln -sf /usr/lib/systemd/system/seven-guard.service $(TARGET_DIR)/etc/systemd/system/multi-user.target.wants/seven-guard.service
	ln -sf /usr/lib/systemd/system/seven-guard-control.service $(TARGET_DIR)/etc/systemd/system/multi-user.target.wants/seven-guard-control.service
	ln -sf /usr/lib/systemd/system/seven-guard-watch.service $(TARGET_DIR)/etc/systemd/system/multi-user.target.wants/seven-guard-watch.service
endef

$(eval $(generic-package))
