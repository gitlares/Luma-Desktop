# Local Live installer smoke test

Stable 0.1.0+git202701020632.0b798ed on Ubuntu 26.04 amd64, generator based on 5798e04. Local build with a refreshed Ubuntu base cache and Zstandard level 9. Image SHA-256 `91fe5c8b854845b72ff2ee609ea36fce1dde3c17cace06382e0508118f58cc36`. The cache previously included development packages, so a clean build can differ.

QEMU TCG, UEFI, 1280 × 800 at 1×, 3 GiB RAM, offline, read-only USB and one empty 36 GiB virtual disk. The [boot menu](menu.png) opened the [installer](start.png) through Install Luma. Advanced through [location](location.png), keyboard and [disk selection](layout.png). Reviewed the [guided preview](partition-preview.png) and reached [user setup](accounts.png). Some controls repainted slowly in emulation.

Stopped before committing a partition plan. No claim about installed boot, encryption, manual partitioning, dual boot, actual USB hardware, performance or parity with the Ubuntu installer. The default Try Luma entry was checked in the boot configuration only.
