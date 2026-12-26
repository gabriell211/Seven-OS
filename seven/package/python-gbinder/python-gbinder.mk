################################################################################
#
# python-gbinder
#
################################################################################

PYTHON_GBINDER_VERSION = 1.3.1
PYTHON_GBINDER_SOURCE = gbinder-python-$(PYTHON_GBINDER_VERSION).tar.gz
PYTHON_GBINDER_SITE = $(call github,waydroid,gbinder-python,$(PYTHON_GBINDER_VERSION))
PYTHON_GBINDER_SETUP_TYPE = setuptools
PYTHON_GBINDER_LICENSE = GPL-3.0+
PYTHON_GBINDER_LICENSE_FILES = LICENSE debian/copyright
PYTHON_GBINDER_DEPENDENCIES = host-pkgconf host-python-cython libgbinder

$(eval $(python-package))
