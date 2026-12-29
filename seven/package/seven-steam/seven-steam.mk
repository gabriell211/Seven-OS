################################################################################
#
# seven-steam
#
################################################################################

SEVEN_STEAM_VERSION = 0.1.0
SEVEN_STEAM_SITE = $(BR2_EXTERNAL_SEVEN_PATH)/package/seven-steam/files
SEVEN_STEAM_SITE_METHOD = local
SEVEN_STEAM_LICENSE = MIT
SEVEN_STEAM_LICENSE_FILES = LICENSE
SEVEN_STEAM_DEPENDENCIES = bubblewrap ca-certificates python3

define SEVEN_STEAM_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/seven-steam $(TARGET_DIR)/usr/bin/seven-steam
	$(INSTALL) -D -m 0755 $(@D)/seven-steam-prepare $(TARGET_DIR)/usr/libexec/seven-steam-prepare
	$(INSTALL) -D -m 0755 $(@D)/seven-steam-session $(TARGET_DIR)/usr/libexec/seven-steam-session
	$(INSTALL) -D -m 0644 $(@D)/60-seven-games.conf $(TARGET_DIR)/usr/lib/sysctl.d/60-seven-games.conf
	$(INSTALL) -D -m 0644 $(@D)/49-seven-steam.rules $(TARGET_DIR)/etc/polkit-1/rules.d/49-seven-steam.rules
	$(INSTALL) -D -m 0644 $(@D)/seven-steam-prepare.service $(TARGET_DIR)/usr/lib/systemd/system/seven-steam-prepare.service
endef

$(eval $(generic-package))
