# Office test over a real cable, 2026-12-17

Done by the user, who reported with screenshots; read and recorded by Claude. Label: REAL wire, sender is a script and no camera.
App: OLKIV TRACE 0.2.0, notarized, installed in /Applications. Mac: USB 2.5G Ethernet adapter at 1 Gbit/s. Sender: an office
Windows PC in the same /24. The office network has a router and other devices, so it was not isolated. Addresses, MAC and
screenshots are not stored here.

The PC ran a PowerShell loop that sent one fixed D1 packet by UDP to the Mac, port 40000, 60 times a second:
`D1072D0000E940000120000134A0FF72100177080003E800FFFF000032`. TRACE captured with Direct UDP. No network setting was changed.

| Check | Result |
|---|---|
| Values: camera 7, pan 90, tilt -45.5, roll 2.25, X 1234.5, Y -567.75, Z 1500.125, zoom 1000, focus 65535 | all shown exactly |
| Rate | 60.00 pps |
| 60 s run: the script sends at most 3,600 | RX 3,600, valid D1 3,600, checksum errors 0, app queue drops 0 |
| After the end | stream "끊김", "UDP 중단", position hidden, age of the last packet shown |
| USB adapter pulled out during a second run | "연결 끊김" and a message naming the adapter; position hidden; counters kept (561) |
| Plugged in again | the same capture went on without a click: 60.00 pps, RX 815, same stream, errors 0; gap about 17 s |
| End of the second run (planned 180 s) | RX 9,079, app queue drops 0. The gap explains about 1,000 of the 1,721 missing packets; the user confirmed that the capture was stopped before the sender ended, which accounts for the rest |
| Adapter after that (`trace-cli nics`) | same name, MAC, fingerprint, speed, address and default route as before |
| Adapter values against `ifconfig` (`compare-nics.py`, before the test) | equal |

## What this does not show
- H01 is PASS for this Mac and this USB adapter. The screen of the app next to System Settings (screenshots of the user): name, link,
  address, mask and manual setting are equal; Wi-Fi and Tailscale too. MAC and speed were not on those pictures. They were
  compared with `ifconfig` and `networksetup` instead, and are equal. Other adapters are untested.
- H03 stays NOT_RUN: no discovery was run, no bytes were compared with Wireshark, no passive capture. Its reception part worked.
- H08 stays NOT_RUN: it needs two Macs on an isolated network and the generator of TRACE. Nothing was sent by TRACE here.
- H04: no camera or robot. The values never moved. The jitter (about 6 ms) is probably that of the PowerShell timer.
- The number that PowerShell printed was not reported. 3,600 received of at most 3,600 sent leaves no room for a loss.
