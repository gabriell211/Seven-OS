################################################################################
#
# seven-browser
#
################################################################################

SEVEN_BROWSER_VERSION = 0.1.0
SEVEN_BROWSER_SITE = $(BR2_EXTERNAL_SEVEN_PATH)/package/seven-browser/files
SEVEN_BROWSER_SITE_METHOD = local
SEVEN_BROWSER_LICENSE = MIT
SEVEN_BROWSER_LICENSE_FILES = LICENSE
SEVEN_BROWSER_DEPENDENCIES = \
	host-pkgconf libgtk3 webkitgtk gdk-pixbuf librsvg \
	bubblewrap xdg-dbus-proxy ca-certificates glib-networking \
	gst1-plugins-good $(if $(BR2_PACKAGE_PIPEWIRE_GSTREAMER),pipewire) \
	adwaita-icon-theme hicolor-icon-theme cantarell shared-mime-info

$(eval $(cmake-package))
