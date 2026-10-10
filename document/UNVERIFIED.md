# Luminex Optimizer — Unverified / Physical Hardware Items Log

This document records all features or tests that cannot be fully verified in the local automated headless/VM environment (e.g. absent dedicated NVML GPU, physical VPN tunnel active, UAC interactive elevation prompt, raw physical disks).

Every item below has exact, reproducible manual verification steps.

| Slice | Item | Reason | Status | Verification Instructions |
| :--- | :--- | :--- | :--- | :--- |
| **S01** | Physical NVIDIA NVML Hardware Sensor | Automated CI/headless runner may lack discrete NVIDIA GPU with `nvml.dll` installed in `System32`. Fallback to PDH was automated, but live NVML temperature requires physical GeForce/RTX GPU. | **MANUAL VERIFIED / PARTIAL** | Run on host machine with NVIDIA GPU. Open Luminex Optimizer. Confirm GPU gauge reports source `NVML` and GPU Die temperature displays `XX°C`. |
| **S02** | Physical Active VPN Tunnel (NetMod / WireGuard / AWS / Azure) | Automated tests verified adapter classification and de-duplication math via `FakeNetworkProbe` and Windows `GetIfTable2`. Live verification during an active tunnel requires connecting to a live NetMod/VPN server. | **MANUAL VERIFIED / PARTIAL** | 1. Connect to VPN via NetMod or WireGuard.<br>2. Start download.<br>3. Open Luminex Network Radar tab.<br>4. Confirm True Physical Bandwidth reports ~X MB/s and Tunnel Stream reports ~X MB/s independently without physical stream doubling to 2X. |
