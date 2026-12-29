################################################################################
#
# seven-desktop
#
################################################################################

SEVEN_DESKTOP_VERSION = 0.1.0
SEVEN_DESKTOP_SITE = $(BR2_EXTERNAL_SEVEN_PATH)/package/seven-desktop/files
SEVEN_DESKTOP_SITE_METHOD = local
SEVEN_DESKTOP_LICENSE = MIT
SEVEN_DESKTOP_LICENSE_FILES = LICENSE
SEVEN_DESKTOP_DEPENDENCIES = host-pkgconf host-wayland wayland qt6base qt6declarative qt6wayland qt6svg dbus pipewire wireplumber
SEVEN_DESKTOP_CONF_OPTS += -DSEVEN_VENDOR_ICON_DIR=$(BR2_EXTERNAL_SEVEN_PATH)/package/seven-core-apps/files/store-icons

define SEVEN_DESKTOP_USERS
	- - video -1 - - - - -
	- - render -1 - - - - -
	- - input -1 - - - - -
	- - audio -1 - - - - -
	- - plugdev -1 - - - - -
	- - netdev -1 - - - - -
	seven 1000 seven 1000 * /home/seven /bin/sh video,render,input,audio,plugdev,netdev Seven Desktop User
endef

define SEVEN_DESKTOP_INSTALL_SESSION
	$(INSTALL) -D -m 0644 $(@D)/default-keymap \
		$(TARGET_DIR)/etc/skel/.config/seven/keymap
	$(INSTALL) -D -m 0755 $(@D)/seven-session \
		$(TARGET_DIR)/usr/bin/seven-session
	$(INSTALL) -D -m 0755 $(@D)/seven-live-keyring \
		$(TARGET_DIR)/usr/libexec/seven-live-keyring
endef
SEVEN_DESKTOP_POST_INSTALL_TARGET_HOOKS += SEVEN_DESKTOP_INSTALL_SESSION

define SEVEN_DESKTOP_INSTALL_INIT_SYSV
	$(INSTALL) -D -m 0755 $(@D)/S70seven-desktop \
		$(TARGET_DIR)/etc/init.d/S70seven-desktop
endef

ifeq ($(BR2_PACKAGE_LINUX_PAM)$(BR2_PACKAGE_SYSTEMD_LOGIND),yy)
define SEVEN_DESKTOP_INSTALL_SEAT
	$(INSTALL) -D -m 0644 $(@D)/seven-desktop.pam $(TARGET_DIR)/etc/pam.d/seven-desktop
	$(INSTALL) -D -m 0644 $(@D)/seat.conf $(TARGET_DIR)/usr/lib/systemd/system/seven-desktop.service.d/seat.conf
endef
endif

define SEVEN_DESKTOP_INSTALL_INIT_SYSTEMD
	$(SEVEN_DESKTOP_INSTALL_SEAT)
	$(INSTALL) -D -m 0644 $(@D)/seven-session-runtime.service \
		$(TARGET_DIR)/usr/lib/systemd/system/seven-session-runtime.service
	$(INSTALL) -D -m 0644 $(@D)/seven-desktop.service \
		$(TARGET_DIR)/usr/lib/systemd/system/seven-desktop.service
	mkdir -p $(TARGET_DIR)/etc/systemd/system/graphical.target.wants
	ln -sf /usr/lib/systemd/system/seven-session-runtime.service \
		$(TARGET_DIR)/etc/systemd/system/graphical.target.wants/seven-session-runtime.service
	ln -sf /usr/lib/systemd/system/seven-desktop.service \
		$(TARGET_DIR)/etc/systemd/system/graphical.target.wants/seven-desktop.service
endef

$(eval $(cmake-package))
