SEVEN_MAIL_VERSION = 0.2.0
SEVEN_MAIL_SITE = $(BR2_EXTERNAL_SEVEN_PATH)/package/seven-mail/files
SEVEN_MAIL_SITE_METHOD = local
SEVEN_MAIL_LICENSE = MIT
SEVEN_MAIL_LICENSE_FILES = LICENSE
SEVEN_MAIL_DEPENDENCIES = python3 python-gobject libgtk3 ca-certificates shared-mime-info

define SEVEN_MAIL_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/seven-mail $(TARGET_DIR)/usr/bin/seven-mail
	$(INSTALL) -D -m 0644 $(@D)/seven-mail.desktop $(TARGET_DIR)/usr/share/applications/seven-mail.desktop
endef

$(eval $(generic-package))
