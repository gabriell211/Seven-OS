################################################################################
#
# seven-setup
#
################################################################################

SEVEN_SETUP_VERSION = 0.1.0
SEVEN_SETUP_SITE = $(BR2_EXTERNAL_SEVEN_PATH)/package/seven-setup/files
SEVEN_SETUP_SITE_METHOD = local
SEVEN_SETUP_LICENSE = MIT
SEVEN_SETUP_LICENSE_FILES = LICENSE
SEVEN_SETUP_DEPENDENCIES = qt6base qt6declarative seven-desktop seven-system-tools dbus-python python-gobject
SEVEN_SETUP_CONF_OPTS += -DSEVEN_ART=$(BR2_EXTERNAL_SEVEN_PATH)/package/seven-desktop/files

define SEVEN_SETUP_INSTALL_SERVICE
	$(INSTALL) -D -m 0755 $(@D)/service/seven-installer $(TARGET_DIR)/usr/libexec/seven-installer
	$(INSTALL) -D -m 0644 $(@D)/service/org.seven.Installer.conf $(TARGET_DIR)/usr/share/dbus-1/system.d/org.seven.Installer.conf
	$(INSTALL) -D -m 0644 $(@D)/service/seven-installer.service $(TARGET_DIR)/usr/lib/systemd/system/seven-installer.service
	mkdir -p $(TARGET_DIR)/etc/systemd/system/multi-user.target.wants $(TARGET_DIR)/var/lib/seven
	ln -sf /usr/lib/systemd/system/seven-installer.service $(TARGET_DIR)/etc/systemd/system/multi-user.target.wants/seven-installer.service
	touch $(TARGET_DIR)/var/lib/seven/first-boot
endef
SEVEN_SETUP_POST_INSTALL_TARGET_HOOKS += SEVEN_SETUP_INSTALL_SERVICE

$(eval $(cmake-package))
