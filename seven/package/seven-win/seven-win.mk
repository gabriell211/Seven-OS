################################################################################
#
# seven-win
#
################################################################################

SEVEN_WIN_VERSION = 0.2.0
SEVEN_WIN_SITE = $(BR2_EXTERNAL_SEVEN_PATH)/package/seven-win/files
SEVEN_WIN_SITE_METHOD = local
SEVEN_WIN_DEPENDENCIES = wine
SEVEN_WIN_LICENSE = MIT
SEVEN_WIN_LICENSE_FILES = LICENSE

define SEVEN_WIN_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0644 $(BR2_EXTERNAL_SEVEN_PATH)/package/seven-desktop/files/wallpapers/aura.jpg $(TARGET_DIR)/usr/share/seven-win/aura.jpg
	$(INSTALL) -D -m 0755 $(@D)/seven-win-x11 $(TARGET_DIR)/usr/libexec/seven-win-x11
	$(INSTALL) -D -m 0755 $(@D)/Xwayland $(TARGET_DIR)/usr/libexec/seven-x11/Xwayland
	$(INSTALL) -D -m 0755 $(@D)/seven-winexec \
		$(TARGET_DIR)/usr/bin/seven-winexec
	$(INSTALL) -D -m 0755 $(@D)/seven-wininstall \
		$(TARGET_DIR)/usr/bin/seven-wininstall
	$(INSTALL) -D -m 0644 $(@D)/70-seven-win.conf \
		$(TARGET_DIR)/usr/lib/binfmt.d/70-seven-win.conf
	$(INSTALL) -D -m 0644 $(@D)/seven-windows.conf \
		$(TARGET_DIR)/etc/seven/seven-windows.conf
endef

$(eval $(generic-package))
