// Written by the test in src-tauri/src/tests/contracts.rs. Do not edit.
import type * as c from "./contracts";

export const appInfo = {
  "version": "1.2.3",
  "os": "macos",
  "arch": "aarch64"
} satisfies c.AppInfo;

export const nicInventory = {
  "adapters": [
    {
      "bsdName": "en7",
      "present": true,
      "hardwareName": "USB LAN",
      "kind": "ETHERNET",
      "mac": "02:00:00:00:00:01",
      "hardwareMac": "02:00:00:00:00:01",
      "link": "UP",
      "speedBps": 1000000000,
      "ipv4": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": true,
      "fingerprint": "ethernet/02:00:00:00:00:01",
      "services": [
        {
          "id": "8D6C",
          "name": "USB LAN",
          "enabled": true,
          "ipv4Method": "STATIC",
          "staticIpv4": [
            {
              "address": "2.0.0.10",
              "prefix": 24
            }
          ],
          "staticRouter": "2.0.0.1"
        },
        {
          "id": "8D6C",
          "name": null,
          "enabled": false,
          "ipv4Method": "DHCP",
          "staticIpv4": [],
          "staticRouter": null
        },
        {
          "id": "8D6C",
          "name": null,
          "enabled": false,
          "ipv4Method": "OTHER",
          "staticIpv4": [],
          "staticRouter": null
        },
        {
          "id": "8D6C",
          "name": null,
          "enabled": false,
          "ipv4Method": "UNKNOWN",
          "staticIpv4": [],
          "staticRouter": null
        }
      ]
    },
    {
      "bsdName": null,
      "present": false,
      "hardwareName": null,
      "kind": "WIFI",
      "mac": null,
      "hardwareMac": null,
      "link": "DOWN",
      "speedBps": null,
      "ipv4": [
        {
          "address": "2.0.0.10",
          "prefix": null
        }
      ],
      "gateway": null,
      "defaultRoute": false,
      "fingerprint": null,
      "services": [
        {
          "id": "8D6C",
          "name": "USB LAN",
          "enabled": true,
          "ipv4Method": "STATIC",
          "staticIpv4": [
            {
              "address": "2.0.0.10",
              "prefix": 24
            }
          ],
          "staticRouter": "2.0.0.1"
        },
        {
          "id": "8D6C",
          "name": null,
          "enabled": false,
          "ipv4Method": "DHCP",
          "staticIpv4": [],
          "staticRouter": null
        },
        {
          "id": "8D6C",
          "name": null,
          "enabled": false,
          "ipv4Method": "OTHER",
          "staticIpv4": [],
          "staticRouter": null
        },
        {
          "id": "8D6C",
          "name": null,
          "enabled": false,
          "ipv4Method": "UNKNOWN",
          "staticIpv4": [],
          "staticRouter": null
        }
      ]
    },
    {
      "bsdName": null,
      "present": false,
      "hardwareName": null,
      "kind": "VPN",
      "mac": null,
      "hardwareMac": null,
      "link": "UNKNOWN",
      "speedBps": null,
      "ipv4": [
        {
          "address": "2.0.0.10",
          "prefix": null
        }
      ],
      "gateway": null,
      "defaultRoute": false,
      "fingerprint": null,
      "services": [
        {
          "id": "8D6C",
          "name": "USB LAN",
          "enabled": true,
          "ipv4Method": "STATIC",
          "staticIpv4": [
            {
              "address": "2.0.0.10",
              "prefix": 24
            }
          ],
          "staticRouter": "2.0.0.1"
        },
        {
          "id": "8D6C",
          "name": null,
          "enabled": false,
          "ipv4Method": "DHCP",
          "staticIpv4": [],
          "staticRouter": null
        },
        {
          "id": "8D6C",
          "name": null,
          "enabled": false,
          "ipv4Method": "OTHER",
          "staticIpv4": [],
          "staticRouter": null
        },
        {
          "id": "8D6C",
          "name": null,
          "enabled": false,
          "ipv4Method": "UNKNOWN",
          "staticIpv4": [],
          "staticRouter": null
        }
      ]
    },
    {
      "bsdName": null,
      "present": false,
      "hardwareName": null,
      "kind": "VIRTUAL",
      "mac": null,
      "hardwareMac": null,
      "link": "UNKNOWN",
      "speedBps": null,
      "ipv4": [
        {
          "address": "2.0.0.10",
          "prefix": null
        }
      ],
      "gateway": null,
      "defaultRoute": false,
      "fingerprint": null,
      "services": [
        {
          "id": "8D6C",
          "name": "USB LAN",
          "enabled": true,
          "ipv4Method": "STATIC",
          "staticIpv4": [
            {
              "address": "2.0.0.10",
              "prefix": 24
            }
          ],
          "staticRouter": "2.0.0.1"
        },
        {
          "id": "8D6C",
          "name": null,
          "enabled": false,
          "ipv4Method": "DHCP",
          "staticIpv4": [],
          "staticRouter": null
        },
        {
          "id": "8D6C",
          "name": null,
          "enabled": false,
          "ipv4Method": "OTHER",
          "staticIpv4": [],
          "staticRouter": null
        },
        {
          "id": "8D6C",
          "name": null,
          "enabled": false,
          "ipv4Method": "UNKNOWN",
          "staticIpv4": [],
          "staticRouter": null
        }
      ]
    }
  ]
} satisfies c.NicInventory;

export const inventoryErrors = [
  {
    "code": "INTERFACE_LIST_UNAVAILABLE"
  },
  {
    "code": "NETWORK_STATE_UNAVAILABLE"
  },
  {
    "code": "NETWORK_SETTINGS_UNAVAILABLE"
  }
] satisfies c.InventoryError[];

export const profileList = {
  "profiles": [
    {
      "id": 1,
      "profile": {
        "name": "Stage",
        "nic": {
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "label": "USB LAN"
        },
        "ipv4": "2.0.0.10/24",
        "target": "2.0.0.5",
        "ports": [
          45127
        ],
        "expectedRate": 59.94,
        "cameraId": 7,
        "aliases": [
          {
            "address": "2.0.0.5",
            "name": "Receiver"
          }
        ]
      }
    },
    {
      "id": 2,
      "profile": {
        "name": "Empty",
        "nic": null,
        "ipv4": null,
        "target": null,
        "ports": [],
        "expectedRate": null,
        "cameraId": null,
        "aliases": []
      }
    }
  ],
  "damagedFile": "/profiles.damaged-1.json"
} satisfies c.ProfileList;

export const profileInputs = [
  {
    "aliases": [
      {
        "address": "2.0.0.5",
        "name": "Receiver"
      }
    ],
    "cameraId": 7,
    "expectedRate": 59.94,
    "ipv4": "2.0.0.10/24",
    "name": "Stage",
    "nic": {
      "fingerprint": "ethernet/02:00:00:00:00:01",
      "label": "USB LAN"
    },
    "ports": [
      45127
    ],
    "target": "2.0.0.5"
  },
  {
    "name": "Empty"
  }
] satisfies c.ProfileInput[];

export const storeErrors = [
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_NAME"
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_NIC"
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_IPV4",
      "reason": {
        "code": "INVALID_ADDRESS"
      }
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_IPV4",
      "reason": {
        "code": "INVALID_PREFIX"
      }
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_IPV4",
      "reason": {
        "code": "UNUSABLE_HOST"
      }
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_TARGET"
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_PORT",
      "port": -1
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "DUPLICATE_PORT",
      "port": 1
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "TOO_MANY_PORTS"
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_EXPECTED_RATE"
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_CAMERA_ID"
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_ALIAS",
      "index": 0
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "DUPLICATE_ALIAS",
      "index": 1
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "TOO_MANY_ALIASES"
    }
  },
  {
    "code": "PROFILE_NOT_FOUND",
    "id": 9
  },
  {
    "code": "TOO_MANY_PROFILES"
  },
  {
    "code": "IMPORT_REJECTED",
    "reason": {
      "code": "TOO_LARGE"
    }
  },
  {
    "code": "IMPORT_REJECTED",
    "reason": {
      "code": "MALFORMED"
    }
  },
  {
    "code": "IMPORT_REJECTED",
    "reason": {
      "code": "UNSUPPORTED_VERSION",
      "found": 2
    }
  },
  {
    "code": "IMPORT_REJECTED",
    "reason": {
      "code": "INVALID_PROFILE",
      "index": 0,
      "reason": {
        "code": "INVALID_NAME"
      }
    }
  },
  {
    "code": "STORE_IN_USE"
  },
  {
    "code": "UNSUPPORTED_VERSION",
    "found": 2
  },
  {
    "code": "STORAGE_FULL"
  },
  {
    "code": "STORAGE_FAILED",
    "osError": 13
  },
  {
    "code": "STORAGE_FAILED",
    "osError": null
  }
] satisfies c.StoreError[];

export const captureRequests = [
  {
    "expectedRate": 59.94,
    "source": {
      "address": "0.0.0.0",
      "interface": null,
      "port": 45127,
      "provider": "DIRECT_UDP"
    }
  },
  {
    "expectedRate": null,
    "source": {
      "filter": "udp port 45127",
      "interface": "en7",
      "promiscuous": true,
      "provider": "PCAP"
    }
  }
] satisfies c.CaptureRequest[];

export const captureErrors = [
  {
    "code": "MULTICAST_UNSUPPORTED"
  },
  {
    "code": "INTERFACE_NOT_FOUND",
    "name": "en9"
  },
  {
    "code": "BIND_FAILED",
    "reason": "ADDRESS_IN_USE",
    "osError": 48
  },
  {
    "code": "BIND_FAILED",
    "reason": "ADDRESS_NOT_AVAILABLE",
    "osError": 48
  },
  {
    "code": "BIND_FAILED",
    "reason": "PERMISSION_DENIED",
    "osError": 48
  },
  {
    "code": "BIND_FAILED",
    "reason": "OTHER",
    "osError": 48
  },
  {
    "code": "SOCKET_FAILED",
    "osError": null
  },
  {
    "code": "PERMISSION_DENIED"
  },
  {
    "code": "INTERFACE_DOWN",
    "name": "en9"
  },
  {
    "code": "FILTER_NAME_NOT_ALLOWED",
    "word": "example"
  },
  {
    "code": "FILTER_INVALID",
    "detail": "syntax error"
  },
  {
    "code": "UNSUPPORTED_LINK_TYPE",
    "linkType": 127
  },
  {
    "code": "PCAP_FAILED",
    "detail": "read error"
  },
  {
    "code": "FILE_UNREADABLE",
    "osError": 2
  },
  {
    "code": "FILE_INVALID",
    "detail": "truncated"
  },
  {
    "code": "WORKER_FAILED"
  }
] satisfies c.CaptureError[];

export const sessionErrors = [
  {
    "code": "INVALID_ADDRESS"
  },
  {
    "code": "INVALID_PORT"
  },
  {
    "code": "INVALID_EXPECTED_RATE"
  },
  {
    "code": "TOO_MANY_SESSIONS"
  },
  {
    "code": "SESSION_NOT_FOUND",
    "sessionId": 3
  },
  {
    "code": "PERMISSION_DENIED"
  }
] satisfies c.SessionError[];

export const sessionStats = [
  {
    "sessionId": 7,
    "state": "RUNNING",
    "receivedPackets": 3,
    "receivedBytes": 60,
    "queueDrops": 0,
    "kernelDrops": null,
    "skippedFrames": null
  },
  {
    "sessionId": 7,
    "state": "STOPPED",
    "receivedPackets": 3,
    "receivedBytes": 60,
    "queueDrops": 0,
    "kernelDrops": 1,
    "skippedFrames": {
      "fragmented": 0,
      "truncated": 0,
      "malformed": 0,
      "ipv6": 0,
      "otherProtocol": 0
    }
  },
  {
    "sessionId": 7,
    "state": "FAILED",
    "error": {
      "code": "INTERFACE_NOT_FOUND",
      "name": "en7"
    },
    "receivedPackets": 3,
    "receivedBytes": 60,
    "queueDrops": 0,
    "kernelDrops": 1,
    "skippedFrames": {
      "fragmented": 0,
      "truncated": 0,
      "malformed": 0,
      "ipv6": 0,
      "otherProtocol": 0
    }
  }
] satisfies c.SessionStats[];

export const captureBatch = {
  "batch": 1,
  "last": false,
  "elapsedMs": 100.5,
  "packets": [
    {
      "seq": 1,
      "atMs": 16.5,
      "unixMicros": 1797348170342920,
      "flow": {
        "capturePoint": "direct_udp:en7",
        "src": "2.0.0.20:50000",
        "dst": {
          "address": "2.0.0.10",
          "port": 45127
        }
      },
      "payloadHex": "D1072D0000E940000120000134A0FF721001770800000000000000001B",
      "d1": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 0,
        "focusRaw": 0,
        "spare": [
          0,
          0
        ],
        "checksum": 27
      },
      "d1Error": null
    },
    {
      "seq": 2,
      "atMs": 33.0,
      "unixMicros": 1797348170342920,
      "flow": {
        "capturePoint": "direct_udp:en7",
        "src": "2.0.0.20:50000",
        "dst": {
          "address": null,
          "port": 45127
        }
      },
      "payloadHex": "D1072D0000E940000120000134A0FF7210017708000000000000000000",
      "d1": null,
      "d1Error": {
        "code": "CHECKSUM_MISMATCH",
        "expected": 27,
        "actual": 0
      }
    },
    {
      "seq": 3,
      "atMs": 49.5,
      "unixMicros": 1797348170342920,
      "flow": {
        "capturePoint": "direct_udp:en7",
        "src": "2.0.0.20:50000",
        "dst": {
          "address": null,
          "port": 45127
        }
      },
      "payloadHex": "0000000000000000000000000000000000000000000000000000000000",
      "d1": null,
      "d1Error": {
        "code": "INVALID_HEADER",
        "actual": 0
      }
    },
    {
      "seq": 4,
      "atMs": 66.0,
      "unixMicros": 1797348170342920,
      "flow": {
        "capturePoint": "direct_udp:en7",
        "src": "2.0.0.20:50000",
        "dst": {
          "address": null,
          "port": 45127
        }
      },
      "payloadHex": "6869",
      "d1": null,
      "d1Error": {
        "code": "INVALID_LENGTH",
        "actual": 2
      }
    }
  ],
  "omittedPackets": 0,
  "stats": {
    "sessionId": 7,
    "state": "RUNNING",
    "receivedPackets": 3,
    "receivedBytes": 60,
    "queueDrops": 0,
    "kernelDrops": null,
    "skippedFrames": null
  },
  "metrics": {
    "streams": [
      {
        "key": {
          "capturePoint": "direct_udp:en7",
          "src": "2.0.0.20:50000",
          "dst": {
            "address": null,
            "port": 45127
          },
          "cameraId": 1
        },
        "activity": "ACTIVE",
        "movement": "UNKNOWN",
        "validPackets": 1,
        "checksumErrors": 1,
        "recoveries": 0,
        "lastSeenAgeMs": 84.0,
        "windowMs": 84.0,
        "pps": null,
        "interarrivalJitterMs": null,
        "gapEstimate": null
      },
      {
        "key": {
          "capturePoint": "direct_udp:en7",
          "src": "2.0.0.20:50000",
          "dst": {
            "address": null,
            "port": 45127
          },
          "cameraId": 2
        },
        "activity": "QUIET",
        "movement": "MOVING",
        "validPackets": 1,
        "checksumErrors": 1,
        "recoveries": 0,
        "lastSeenAgeMs": 84.0,
        "windowMs": 84.0,
        "pps": 59.5,
        "interarrivalJitterMs": 0.25,
        "gapEstimate": {
          "longIntervals": 0,
          "unfilledSlots": 0
        }
      },
      {
        "key": {
          "capturePoint": "direct_udp:en7",
          "src": "2.0.0.20:50000",
          "dst": {
            "address": null,
            "port": 45127
          },
          "cameraId": 3
        },
        "activity": "STALE",
        "movement": "STATIC",
        "validPackets": 1,
        "checksumErrors": 1,
        "recoveries": 0,
        "lastSeenAgeMs": 84.0,
        "windowMs": 84.0,
        "pps": 59.5,
        "interarrivalJitterMs": 0.25,
        "gapEstimate": {
          "longIntervals": 0,
          "unfilledSlots": 0
        }
      },
      {
        "key": {
          "capturePoint": "direct_udp:en7",
          "src": "2.0.0.20:50000",
          "dst": {
            "address": null,
            "port": 45127
          },
          "cameraId": 4
        },
        "activity": "RECOVERED",
        "movement": "STATIC",
        "validPackets": 1,
        "checksumErrors": 1,
        "recoveries": 0,
        "lastSeenAgeMs": 84.0,
        "windowMs": 84.0,
        "pps": 59.5,
        "interarrivalJitterMs": 0.25,
        "gapEstimate": {
          "longIntervals": 0,
          "unfilledSlots": 0
        }
      }
    ],
    "unattributedChecksumErrors": 0,
    "evictedStreams": 0,
    "untrackedPackets": 0
  }
} satisfies c.CaptureBatch;

export const scanRequests = [
  {
    "interface": "en7",
    "range": "2.0.0.0/30"
  }
] satisfies c.ScanRequest[];

export const scanOffer = {
  "token": "00c0ffee00c0ffee",
  "interface": "en7",
  "addresses": [
    "2.0.0.1",
    "2.0.0.2"
  ],
  "excluded": [
    "2.0.0.0",
    "2.0.0.3"
  ],
  "expiresInSeconds": 60
} satisfies c.ScanOffer;

export const scanErrors = [
  {
    "code": "ADAPTERS_UNAVAILABLE",
    "reason": {
      "code": "INTERFACE_LIST_UNAVAILABLE"
    }
  },
  {
    "code": "ADAPTER_NOT_FOUND"
  },
  {
    "code": "VPN_UNSUPPORTED"
  },
  {
    "code": "LINK_DOWN"
  },
  {
    "code": "NO_SUBNET"
  },
  {
    "code": "INVALID_TARGETS",
    "reason": {
      "code": "INVALID_RANGE"
    }
  },
  {
    "code": "INVALID_TARGETS",
    "reason": {
      "code": "TOO_MANY_ADDRESSES",
      "limit": 256
    }
  },
  {
    "code": "INVALID_TARGETS",
    "reason": {
      "code": "OFF_LINK"
    }
  },
  {
    "code": "INVALID_TARGETS",
    "reason": {
      "code": "NOTHING_TO_PROBE"
    }
  },
  {
    "code": "NOT_DIRECT",
    "address": "2.0.0.1"
  },
  {
    "code": "ROUTE_UNAVAILABLE",
    "osError": 51
  },
  {
    "code": "SOCKET_FAILED",
    "osError": null
  },
  {
    "code": "APPROVAL_REQUIRED"
  },
  {
    "code": "APPROVAL_EXPIRED"
  },
  {
    "code": "ALREADY_RUNNING"
  },
  {
    "code": "WORKER_FAILED"
  }
] satisfies c.ScanError[];

export const scanReports = [
  {
    "scanId": 1,
    "interface": "en7",
    "state": "RUNNING",
    "targetCount": 6,
    "results": [
      {
        "address": "2.0.0.1",
        "status": "REPLIED",
        "rttMs": 0.42000000000000004,
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": false
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.2",
        "status": "ARP_ONLY",
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": false
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.3",
        "status": "UNKNOWN",
        "reason": {
          "code": "NO_REPLY"
        },
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": true
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.4",
        "status": "UNKNOWN",
        "reason": {
          "code": "SEND_FAILED",
          "osError": 65
        },
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": null
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.5",
        "status": "UNKNOWN",
        "reason": {
          "code": "INTERRUPTED"
        },
        "arp": {
          "state": "ABSENT"
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.6",
        "status": "UNKNOWN",
        "reason": {
          "code": "NOT_PROBED"
        },
        "arp": {
          "state": "UNKNOWN"
        },
        "unixMicros": 1797348170342920
      }
    ]
  },
  {
    "scanId": 1,
    "interface": "en7",
    "state": "COMPLETED",
    "targetCount": 6,
    "results": [
      {
        "address": "2.0.0.1",
        "status": "REPLIED",
        "rttMs": 0.42000000000000004,
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": false
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.2",
        "status": "ARP_ONLY",
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": false
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.3",
        "status": "UNKNOWN",
        "reason": {
          "code": "NO_REPLY"
        },
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": true
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.4",
        "status": "UNKNOWN",
        "reason": {
          "code": "SEND_FAILED",
          "osError": 65
        },
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": null
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.5",
        "status": "UNKNOWN",
        "reason": {
          "code": "INTERRUPTED"
        },
        "arp": {
          "state": "ABSENT"
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.6",
        "status": "UNKNOWN",
        "reason": {
          "code": "NOT_PROBED"
        },
        "arp": {
          "state": "UNKNOWN"
        },
        "unixMicros": 1797348170342920
      }
    ]
  },
  {
    "scanId": 1,
    "interface": "en7",
    "state": "CANCELLED",
    "targetCount": 6,
    "results": [
      {
        "address": "2.0.0.1",
        "status": "REPLIED",
        "rttMs": 0.42000000000000004,
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": false
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.2",
        "status": "ARP_ONLY",
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": false
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.3",
        "status": "UNKNOWN",
        "reason": {
          "code": "NO_REPLY"
        },
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": true
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.4",
        "status": "UNKNOWN",
        "reason": {
          "code": "SEND_FAILED",
          "osError": 65
        },
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": null
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.5",
        "status": "UNKNOWN",
        "reason": {
          "code": "INTERRUPTED"
        },
        "arp": {
          "state": "ABSENT"
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.6",
        "status": "UNKNOWN",
        "reason": {
          "code": "NOT_PROBED"
        },
        "arp": {
          "state": "UNKNOWN"
        },
        "unixMicros": 1797348170342920
      }
    ]
  },
  {
    "scanId": 1,
    "interface": "en7",
    "state": "FAILED",
    "error": {
      "code": "WORKER_FAILED"
    },
    "targetCount": 6,
    "results": [
      {
        "address": "2.0.0.1",
        "status": "REPLIED",
        "rttMs": 0.42000000000000004,
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": false
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.2",
        "status": "ARP_ONLY",
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": false
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.3",
        "status": "UNKNOWN",
        "reason": {
          "code": "NO_REPLY"
        },
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": true
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.4",
        "status": "UNKNOWN",
        "reason": {
          "code": "SEND_FAILED",
          "osError": 65
        },
        "arp": {
          "state": "PRESENT",
          "mac": "02:00:00:00:00:05",
          "cached": null
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.5",
        "status": "UNKNOWN",
        "reason": {
          "code": "INTERRUPTED"
        },
        "arp": {
          "state": "ABSENT"
        },
        "unixMicros": 1797348170342920
      },
      {
        "address": "2.0.0.6",
        "status": "UNKNOWN",
        "reason": {
          "code": "NOT_PROBED"
        },
        "arp": {
          "state": "UNKNOWN"
        },
        "unixMicros": 1797348170342920
      }
    ]
  }
] satisfies c.ScanReport[];
