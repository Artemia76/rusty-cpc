################################################################################
#
# rusty-cpc : frontal Pi compilé depuis le dépôt local (CD-PIS-009)
#
################################################################################

RUSTY_CPC_VERSION = local
RUSTY_CPC_SITE = $(BR2_EXTERNAL_RUSTY_CPC_PATH)/..
RUSTY_CPC_SITE_METHOD = local
RUSTY_CPC_LICENSE = GPL-3.0-or-later
RUSTY_CPC_LICENSE_FILES = LICENSE
RUSTY_CPC_DEPENDENCIES = host-rustc host-pkgconf alsa-lib
# ni la compilation du PC, ni les médias de l'utilisateur, ni les outils de travail
RUSTY_CPC_OVERRIDE_SRCDIR_RSYNC_EXCLUSIONS = \
	--exclude /target --exclude /media --exclude /.claude-work --exclude /.claude

# Le dépôt est un workspace : pas de « cargo install --path », et les
# dépendances sont téléchargées par cargo (source locale, sans vendoring).
define RUSTY_CPC_BUILD_CMDS
	cd $(@D) && \
	$(TARGET_MAKE_ENV) \
		$(TARGET_CONFIGURE_OPTS) \
		$(PKG_CARGO_ENV) \
		PKG_CONFIG_ALLOW_CROSS=1 \
		cargo build --locked --profile dist -p rusty-cpc-pi
endef

define RUSTY_CPC_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/target/$(RUSTC_TARGET_NAME)/dist/rusty-cpc-pi \
		$(TARGET_DIR)/usr/bin/rusty-cpc-pi
endef

$(eval $(generic-package))
