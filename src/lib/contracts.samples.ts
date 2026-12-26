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

export const routes = [
  {
    "destination": "0.0.0.0",
    "prefix": 0,
    "nextHop": {
      "kind": "GATEWAY",
      "address": "10.1.0.1"
    },
    "interface": "en0",
    "scoped": false,
    "cloned": false
  },
  {
    "destination": "0.0.0.0",
    "prefix": 0,
    "nextHop": {
      "kind": "DIRECT"
    },
    "interface": "utun4",
    "scoped": true,
    "cloned": false
  },
  {
    "destination": "2.0.0.0",
    "prefix": 24,
    "nextHop": {
      "kind": "DIRECT"
    },
    "interface": "en7",
    "scoped": false,
    "cloned": false
  },
  {
    "destination": "100.64.0.0",
    "prefix": 10,
    "nextHop": {
      "kind": "DIRECT"
    },
    "interface": "utun4",
    "scoped": false,
    "cloned": false
  },
  {
    "destination": "192.0.2.7",
    "prefix": 32,
    "nextHop": {
      "kind": "GATEWAY",
      "address": null
    },
    "interface": "en0",
    "scoped": false,
    "cloned": false
  },
  {
    "destination": "198.51.100.0",
    "prefix": 24,
    "nextHop": {
      "kind": "BLOCKED"
    },
    "interface": "lo0",
    "scoped": false,
    "cloned": false
  },
  {
    "destination": "203.0.113.0",
    "prefix": null,
    "nextHop": {
      "kind": "DIRECT"
    },
    "interface": null,
    "scoped": false,
    "cloned": false
  },
  {
    "destination": "203.0.113.9",
    "prefix": 32,
    "nextHop": {
      "kind": "GATEWAY",
      "address": "10.1.0.1"
    },
    "interface": "en0",
    "scoped": true,
    "cloned": true
  }
] satisfies c.RouteEntry[];

export const routeAnswers = [
  {
    "target": "192.0.2.1",
    "state": "ROUTED",
    "route": {
      "destination": "0.0.0.0",
      "prefix": 0,
      "nextHop": {
        "kind": "GATEWAY",
        "address": "10.1.0.1"
      },
      "interface": "en0",
      "scoped": false,
      "cloned": false
    },
    "source": "10.1.2.3"
  },
  {
    "target": "2.0.0.5",
    "state": "ROUTED",
    "route": {
      "destination": "2.0.0.0",
      "prefix": 24,
      "nextHop": {
        "kind": "DIRECT"
      },
      "interface": "en7",
      "scoped": false,
      "cloned": false
    },
    "source": "2.0.0.10"
  },
  {
    "target": "2.0.0.10",
    "state": "ROUTED",
    "route": {
      "destination": "2.0.0.0",
      "prefix": 24,
      "nextHop": {
        "kind": "DIRECT"
      },
      "interface": "en7",
      "scoped": false,
      "cloned": false
    },
    "source": "2.0.0.10"
  },
  {
    "target": "198.51.100.1",
    "state": "ROUTED",
    "route": {
      "destination": "198.51.100.0",
      "prefix": 24,
      "nextHop": {
        "kind": "BLOCKED"
      },
      "interface": "lo0",
      "scoped": false,
      "cloned": false
    },
    "source": null
  },
  {
    "target": "192.0.2.1",
    "state": "NO_ROUTE"
  }
] satisfies c.RouteAnswer[];

export const neighbors = [
  {
    "address": "2.0.0.5",
    "interface": "en7",
    "mac": "02:00:00:00:00:05",
    "state": "LEARNED",
    "group": false
  },
  {
    "address": "2.0.0.6",
    "interface": "en7",
    "mac": "02:00:00:00:00:05",
    "state": "EXPIRED",
    "group": false
  },
  {
    "address": "2.0.0.7",
    "interface": "en7",
    "mac": "02:00:00:00:00:05",
    "state": "PERMANENT",
    "group": false
  },
  {
    "address": "2.0.0.8",
    "interface": "en7",
    "mac": null,
    "state": "INCOMPLETE",
    "group": false
  },
  {
    "address": "2.0.0.9",
    "interface": null,
    "mac": null,
    "state": "UNKNOWN",
    "group": false
  },
  {
    "address": "2.0.0.255",
    "interface": "en7",
    "mac": "ff:ff:ff:ff:ff:ff",
    "state": "LEARNED",
    "group": true
  }
] satisfies c.Neighbor[];

export const routeErrors = [
  {
    "code": "INVALID_ADDRESS"
  },
  {
    "code": "READ_FAILED",
    "osError": 1
  },
  {
    "code": "READ_FAILED",
    "osError": null
  }
] satisfies c.RouteError[];

export const snapshotList = {
  "snapshots": [
    {
      "id": 1,
      "name": "Before rigging",
      "takenUnixMillis": 1797351770342
    },
    {
      "id": 2,
      "name": "After rigging",
      "takenUnixMillis": 1797355370342
    }
  ],
  "limit": 50,
  "damagedFile": "/snapshots.damaged-1.json"
} satisfies c.SnapshotList;

export const comparisonReports = [
  {
    "id": 1,
    "before": {
      "snapshot": {
        "id": 1,
        "name": "Before rigging",
        "takenUnixMillis": 1797351770342
      },
      "takenUnixMillis": 1797351770342
    },
    "after": {
      "snapshot": null,
      "takenUnixMillis": 1797360000000
    },
    "comparison": {
      "adapters": [
        {
          "interface": "en8",
          "label": "USB LAN",
          "matched": "HARDWARE",
          "kind": "CHANGED",
          "fields": [
            {
              "field": "INTERFACE",
              "key": null,
              "kind": "CHANGED",
              "before": [
                "en7"
              ],
              "after": [
                "en8"
              ]
            },
            {
              "field": "PRESENT",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "LINK",
              "key": null,
              "kind": "SAME",
              "before": [
                "UP"
              ],
              "after": [
                "UP"
              ]
            },
            {
              "field": "SPEED",
              "key": null,
              "kind": "SAME",
              "before": [
                "1000000000"
              ],
              "after": [
                "1000000000"
              ]
            },
            {
              "field": "GATEWAY",
              "key": null,
              "kind": "REMOVED",
              "before": [
                "10.1.0.1"
              ],
              "after": []
            },
            {
              "field": "DNS",
              "key": null,
              "kind": "SAME",
              "before": [
                "10.1.0.53"
              ],
              "after": [
                "10.1.0.53"
              ]
            },
            {
              "field": "PRIMARY",
              "key": null,
              "kind": "CHANGED",
              "before": [
                "YES"
              ],
              "after": [
                "NO"
              ]
            },
            {
              "field": "ADDRESS",
              "key": "2.0.0.10",
              "kind": "ADDED",
              "before": [],
              "after": [
                "2.0.0.10/24"
              ]
            },
            {
              "field": "ADDRESS",
              "key": "10.1.2.3",
              "kind": "REMOVED",
              "before": [
                "10.1.2.3/16"
              ],
              "after": []
            },
            {
              "field": "METHOD",
              "key": "USB LAN",
              "kind": "CHANGED",
              "before": [
                "DHCP"
              ],
              "after": [
                "STATIC"
              ]
            }
          ]
        },
        {
          "interface": "en0",
          "label": "Wi-Fi",
          "matched": "HARDWARE",
          "kind": "CHANGED",
          "fields": [
            {
              "field": "INTERFACE",
              "key": null,
              "kind": "SAME",
              "before": [
                "en0"
              ],
              "after": [
                "en0"
              ]
            },
            {
              "field": "PRESENT",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "LINK",
              "key": null,
              "kind": "SAME",
              "before": [
                "UP"
              ],
              "after": [
                "UP"
              ]
            },
            {
              "field": "GATEWAY",
              "key": null,
              "kind": "SAME",
              "before": [
                "172.16.0.1"
              ],
              "after": [
                "172.16.0.1"
              ]
            },
            {
              "field": "DNS",
              "key": null,
              "kind": "UNKNOWN",
              "before": [],
              "after": null
            },
            {
              "field": "PRIMARY",
              "key": null,
              "kind": "CHANGED",
              "before": [
                "NO"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "ADDRESS",
              "key": "172.16.0.9",
              "kind": "UNKNOWN",
              "before": [
                "172.16.0.9/24"
              ],
              "after": null
            },
            {
              "field": "METHOD",
              "key": "Wi-Fi",
              "kind": "SAME",
              "before": [
                "DHCP"
              ],
              "after": [
                "DHCP"
              ]
            }
          ]
        },
        {
          "interface": "utun4",
          "label": null,
          "matched": "NAME",
          "kind": "UNKNOWN",
          "fields": [
            {
              "field": "INTERFACE",
              "key": null,
              "kind": "SAME",
              "before": [
                "utun4"
              ],
              "after": [
                "utun4"
              ]
            },
            {
              "field": "PRESENT",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "LINK",
              "key": null,
              "kind": "UNKNOWN",
              "before": null,
              "after": null
            },
            {
              "field": "PRIMARY",
              "key": null,
              "kind": "SAME",
              "before": [
                "NO"
              ],
              "after": [
                "NO"
              ]
            },
            {
              "field": "ADDRESS",
              "key": "100.64.0.7",
              "kind": "SAME",
              "before": [
                "100.64.0.7/32"
              ],
              "after": [
                "100.64.0.7/32"
              ]
            }
          ]
        },
        {
          "interface": "utun5",
          "label": null,
          "matched": "NONE",
          "kind": "REMOVED",
          "fields": [
            {
              "field": "INTERFACE",
              "key": null,
              "kind": "REMOVED",
              "before": [
                "utun5"
              ],
              "after": []
            },
            {
              "field": "PRESENT",
              "key": null,
              "kind": "REMOVED",
              "before": [
                "YES"
              ],
              "after": []
            },
            {
              "field": "LINK",
              "key": null,
              "kind": "UNKNOWN",
              "before": null,
              "after": []
            },
            {
              "field": "PRIMARY",
              "key": null,
              "kind": "REMOVED",
              "before": [
                "NO"
              ],
              "after": []
            },
            {
              "field": "ADDRESS",
              "key": "100.64.0.7",
              "kind": "REMOVED",
              "before": [
                "100.64.0.7/32"
              ],
              "after": []
            }
          ]
        }
      ],
      "dns": {
        "kind": "CHANGED",
        "before": [
          "10.1.0.53"
        ],
        "after": [
          "172.16.0.1"
        ]
      },
      "routes": [
        {
          "destination": "0.0.0.0",
          "prefix": 0,
          "scoped": false,
          "kind": "CHANGED",
          "before": [
            {
              "hop": {
                "kind": "GATEWAY",
                "address": "10.1.0.1"
              },
              "interface": "en7"
            }
          ],
          "after": [
            {
              "hop": {
                "kind": "GATEWAY",
                "address": "172.16.0.1"
              },
              "interface": "en0"
            }
          ]
        },
        {
          "destination": "2.0.0.0",
          "prefix": 24,
          "scoped": false,
          "kind": "ADDED",
          "before": [],
          "after": [
            {
              "hop": {
                "kind": "DIRECT"
              },
              "interface": "en8"
            }
          ]
        },
        {
          "destination": "10.1.0.0",
          "prefix": 16,
          "scoped": false,
          "kind": "REMOVED",
          "before": [
            {
              "hop": {
                "kind": "DIRECT"
              },
              "interface": "en7"
            }
          ],
          "after": []
        },
        {
          "destination": "127.0.0.0",
          "prefix": 8,
          "scoped": false,
          "kind": "SAME",
          "before": [
            {
              "hop": {
                "kind": "DIRECT"
              },
              "interface": "lo0"
            }
          ],
          "after": [
            {
              "hop": {
                "kind": "DIRECT"
              },
              "interface": "lo0"
            }
          ]
        },
        {
          "destination": "192.0.2.0",
          "prefix": 24,
          "scoped": true,
          "kind": "UNKNOWN",
          "before": [
            {
              "hop": {
                "kind": "GATEWAY",
                "address": null
              },
              "interface": "en0"
            }
          ],
          "after": [
            {
              "hop": {
                "kind": "GATEWAY",
                "address": null
              },
              "interface": "en0"
            }
          ]
        }
      ],
      "routesKnown": true
    }
  },
  {
    "id": 2,
    "before": {
      "snapshot": {
        "id": 1,
        "name": "Before rigging",
        "takenUnixMillis": 1797351770342
      },
      "takenUnixMillis": 1797351770342
    },
    "after": {
      "snapshot": {
        "id": 2,
        "name": "After rigging",
        "takenUnixMillis": 1797355370342
      },
      "takenUnixMillis": 1797355370342
    },
    "comparison": {
      "adapters": [
        {
          "interface": "en7",
          "label": "USB LAN",
          "matched": "HARDWARE",
          "kind": "SAME",
          "fields": [
            {
              "field": "INTERFACE",
              "key": null,
              "kind": "SAME",
              "before": [
                "en7"
              ],
              "after": [
                "en7"
              ]
            },
            {
              "field": "PRESENT",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "LINK",
              "key": null,
              "kind": "SAME",
              "before": [
                "UP"
              ],
              "after": [
                "UP"
              ]
            },
            {
              "field": "SPEED",
              "key": null,
              "kind": "SAME",
              "before": [
                "1000000000"
              ],
              "after": [
                "1000000000"
              ]
            },
            {
              "field": "GATEWAY",
              "key": null,
              "kind": "SAME",
              "before": [
                "10.1.0.1"
              ],
              "after": [
                "10.1.0.1"
              ]
            },
            {
              "field": "DNS",
              "key": null,
              "kind": "SAME",
              "before": [
                "10.1.0.53"
              ],
              "after": [
                "10.1.0.53"
              ]
            },
            {
              "field": "PRIMARY",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "ADDRESS",
              "key": "10.1.2.3",
              "kind": "SAME",
              "before": [
                "10.1.2.3/16"
              ],
              "after": [
                "10.1.2.3/16"
              ]
            },
            {
              "field": "METHOD",
              "key": "USB LAN",
              "kind": "SAME",
              "before": [
                "DHCP"
              ],
              "after": [
                "DHCP"
              ]
            }
          ]
        },
        {
          "interface": "en0",
          "label": "Wi-Fi",
          "matched": "HARDWARE",
          "kind": "SAME",
          "fields": [
            {
              "field": "INTERFACE",
              "key": null,
              "kind": "SAME",
              "before": [
                "en0"
              ],
              "after": [
                "en0"
              ]
            },
            {
              "field": "PRESENT",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "LINK",
              "key": null,
              "kind": "SAME",
              "before": [
                "UP"
              ],
              "after": [
                "UP"
              ]
            },
            {
              "field": "GATEWAY",
              "key": null,
              "kind": "SAME",
              "before": [
                "172.16.0.1"
              ],
              "after": [
                "172.16.0.1"
              ]
            },
            {
              "field": "PRIMARY",
              "key": null,
              "kind": "SAME",
              "before": [
                "NO"
              ],
              "after": [
                "NO"
              ]
            },
            {
              "field": "ADDRESS",
              "key": "172.16.0.9",
              "kind": "SAME",
              "before": [
                "172.16.0.9/24"
              ],
              "after": [
                "172.16.0.9/24"
              ]
            },
            {
              "field": "METHOD",
              "key": "Wi-Fi",
              "kind": "SAME",
              "before": [
                "DHCP"
              ],
              "after": [
                "DHCP"
              ]
            }
          ]
        },
        {
          "interface": "utun4",
          "label": null,
          "matched": "NAME",
          "kind": "UNKNOWN",
          "fields": [
            {
              "field": "INTERFACE",
              "key": null,
              "kind": "SAME",
              "before": [
                "utun4"
              ],
              "after": [
                "utun4"
              ]
            },
            {
              "field": "PRESENT",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "LINK",
              "key": null,
              "kind": "UNKNOWN",
              "before": null,
              "after": null
            },
            {
              "field": "PRIMARY",
              "key": null,
              "kind": "SAME",
              "before": [
                "NO"
              ],
              "after": [
                "NO"
              ]
            },
            {
              "field": "ADDRESS",
              "key": "100.64.0.7",
              "kind": "SAME",
              "before": [
                "100.64.0.7/32"
              ],
              "after": [
                "100.64.0.7/32"
              ]
            }
          ]
        },
        {
          "interface": "utun5",
          "label": null,
          "matched": "NAME",
          "kind": "UNKNOWN",
          "fields": [
            {
              "field": "INTERFACE",
              "key": null,
              "kind": "SAME",
              "before": [
                "utun5"
              ],
              "after": [
                "utun5"
              ]
            },
            {
              "field": "PRESENT",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "LINK",
              "key": null,
              "kind": "UNKNOWN",
              "before": null,
              "after": null
            },
            {
              "field": "PRIMARY",
              "key": null,
              "kind": "SAME",
              "before": [
                "NO"
              ],
              "after": [
                "NO"
              ]
            },
            {
              "field": "ADDRESS",
              "key": "100.64.0.7",
              "kind": "SAME",
              "before": [
                "100.64.0.7/32"
              ],
              "after": [
                "100.64.0.7/32"
              ]
            }
          ]
        }
      ],
      "dns": {
        "kind": "SAME",
        "before": [
          "10.1.0.53"
        ],
        "after": [
          "10.1.0.53"
        ]
      },
      "routes": [
        {
          "destination": "0.0.0.0",
          "prefix": 0,
          "scoped": false,
          "kind": "SAME",
          "before": [
            {
              "hop": {
                "kind": "GATEWAY",
                "address": "10.1.0.1"
              },
              "interface": "en7"
            }
          ],
          "after": [
            {
              "hop": {
                "kind": "GATEWAY",
                "address": "10.1.0.1"
              },
              "interface": "en7"
            }
          ]
        },
        {
          "destination": "10.1.0.0",
          "prefix": 16,
          "scoped": false,
          "kind": "SAME",
          "before": [
            {
              "hop": {
                "kind": "DIRECT"
              },
              "interface": "en7"
            }
          ],
          "after": [
            {
              "hop": {
                "kind": "DIRECT"
              },
              "interface": "en7"
            }
          ]
        },
        {
          "destination": "127.0.0.0",
          "prefix": 8,
          "scoped": false,
          "kind": "SAME",
          "before": [
            {
              "hop": {
                "kind": "DIRECT"
              },
              "interface": "lo0"
            }
          ],
          "after": [
            {
              "hop": {
                "kind": "DIRECT"
              },
              "interface": "lo0"
            }
          ]
        },
        {
          "destination": "192.0.2.0",
          "prefix": 24,
          "scoped": true,
          "kind": "UNKNOWN",
          "before": [
            {
              "hop": {
                "kind": "GATEWAY",
                "address": null
              },
              "interface": "en0"
            }
          ],
          "after": [
            {
              "hop": {
                "kind": "GATEWAY",
                "address": null
              },
              "interface": "en0"
            }
          ]
        }
      ],
      "routesKnown": true
    }
  },
  {
    "id": 3,
    "before": {
      "snapshot": {
        "id": 1,
        "name": "Before rigging",
        "takenUnixMillis": 1797351770342
      },
      "takenUnixMillis": 1797351770342
    },
    "after": {
      "snapshot": null,
      "takenUnixMillis": 1797360000000
    },
    "comparison": {
      "adapters": [
        {
          "interface": "en7",
          "label": "USB LAN",
          "matched": "HARDWARE",
          "kind": "SAME",
          "fields": [
            {
              "field": "INTERFACE",
              "key": null,
              "kind": "SAME",
              "before": [
                "en7"
              ],
              "after": [
                "en7"
              ]
            },
            {
              "field": "PRESENT",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "LINK",
              "key": null,
              "kind": "SAME",
              "before": [
                "UP"
              ],
              "after": [
                "UP"
              ]
            },
            {
              "field": "SPEED",
              "key": null,
              "kind": "SAME",
              "before": [
                "1000000000"
              ],
              "after": [
                "1000000000"
              ]
            },
            {
              "field": "GATEWAY",
              "key": null,
              "kind": "SAME",
              "before": [
                "10.1.0.1"
              ],
              "after": [
                "10.1.0.1"
              ]
            },
            {
              "field": "DNS",
              "key": null,
              "kind": "SAME",
              "before": [
                "10.1.0.53"
              ],
              "after": [
                "10.1.0.53"
              ]
            },
            {
              "field": "PRIMARY",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "ADDRESS",
              "key": "10.1.2.3",
              "kind": "SAME",
              "before": [
                "10.1.2.3/16"
              ],
              "after": [
                "10.1.2.3/16"
              ]
            },
            {
              "field": "METHOD",
              "key": "USB LAN",
              "kind": "SAME",
              "before": [
                "DHCP"
              ],
              "after": [
                "DHCP"
              ]
            }
          ]
        },
        {
          "interface": "en0",
          "label": "Wi-Fi",
          "matched": "HARDWARE",
          "kind": "SAME",
          "fields": [
            {
              "field": "INTERFACE",
              "key": null,
              "kind": "SAME",
              "before": [
                "en0"
              ],
              "after": [
                "en0"
              ]
            },
            {
              "field": "PRESENT",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "LINK",
              "key": null,
              "kind": "SAME",
              "before": [
                "UP"
              ],
              "after": [
                "UP"
              ]
            },
            {
              "field": "GATEWAY",
              "key": null,
              "kind": "SAME",
              "before": [
                "172.16.0.1"
              ],
              "after": [
                "172.16.0.1"
              ]
            },
            {
              "field": "PRIMARY",
              "key": null,
              "kind": "SAME",
              "before": [
                "NO"
              ],
              "after": [
                "NO"
              ]
            },
            {
              "field": "ADDRESS",
              "key": "172.16.0.9",
              "kind": "SAME",
              "before": [
                "172.16.0.9/24"
              ],
              "after": [
                "172.16.0.9/24"
              ]
            },
            {
              "field": "METHOD",
              "key": "Wi-Fi",
              "kind": "SAME",
              "before": [
                "DHCP"
              ],
              "after": [
                "DHCP"
              ]
            }
          ]
        },
        {
          "interface": "utun4",
          "label": null,
          "matched": "NAME",
          "kind": "UNKNOWN",
          "fields": [
            {
              "field": "INTERFACE",
              "key": null,
              "kind": "SAME",
              "before": [
                "utun4"
              ],
              "after": [
                "utun4"
              ]
            },
            {
              "field": "PRESENT",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "LINK",
              "key": null,
              "kind": "UNKNOWN",
              "before": null,
              "after": null
            },
            {
              "field": "PRIMARY",
              "key": null,
              "kind": "SAME",
              "before": [
                "NO"
              ],
              "after": [
                "NO"
              ]
            },
            {
              "field": "ADDRESS",
              "key": "100.64.0.7",
              "kind": "SAME",
              "before": [
                "100.64.0.7/32"
              ],
              "after": [
                "100.64.0.7/32"
              ]
            }
          ]
        },
        {
          "interface": "utun5",
          "label": null,
          "matched": "NAME",
          "kind": "UNKNOWN",
          "fields": [
            {
              "field": "INTERFACE",
              "key": null,
              "kind": "SAME",
              "before": [
                "utun5"
              ],
              "after": [
                "utun5"
              ]
            },
            {
              "field": "PRESENT",
              "key": null,
              "kind": "SAME",
              "before": [
                "YES"
              ],
              "after": [
                "YES"
              ]
            },
            {
              "field": "LINK",
              "key": null,
              "kind": "UNKNOWN",
              "before": null,
              "after": null
            },
            {
              "field": "PRIMARY",
              "key": null,
              "kind": "SAME",
              "before": [
                "NO"
              ],
              "after": [
                "NO"
              ]
            },
            {
              "field": "ADDRESS",
              "key": "100.64.0.7",
              "kind": "SAME",
              "before": [
                "100.64.0.7/32"
              ],
              "after": [
                "100.64.0.7/32"
              ]
            }
          ]
        }
      ],
      "dns": {
        "kind": "UNKNOWN",
        "before": [
          "10.1.0.53"
        ],
        "after": null
      },
      "routes": [],
      "routesKnown": false
    }
  }
] satisfies c.ComparisonReport[];

export const snapshotErrors = [
  {
    "code": "ADAPTERS_UNAVAILABLE",
    "reason": {
      "code": "NETWORK_STATE_UNAVAILABLE"
    }
  },
  {
    "code": "COMPARISON_NOT_FOUND"
  },
  {
    "code": "INVALID_SNAPSHOT_NAME"
  },
  {
    "code": "SNAPSHOT_NOT_FOUND",
    "id": 9
  },
  {
    "code": "TOO_MANY_SNAPSHOTS",
    "limit": 50
  },
  {
    "code": "STORAGE_FULL"
  },
  {
    "code": "INVALID_NAME"
  }
] satisfies c.SnapshotError[];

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
    },
    {
      "id": 3,
      "profile": {
        "name": "Relay",
        "nic": null,
        "ipv4": null,
        "target": null,
        "ports": [
          20000
        ],
        "expectedRate": null,
        "cameraId": null,
        "aliases": [],
        "relay": {
          "listen": "192.168.1.77",
          "sender": "192.168.1.3",
          "source": "2.0.0.53",
          "destination": "2.0.0.5",
          "destinationPort": 20000
        }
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
  },
  {
    "name": "Relay",
    "ports": [
      20000
    ],
    "relay": {
      "destination": "2.0.0.5",
      "destinationPort": 20000,
      "listen": "192.168.1.77",
      "sender": "192.168.1.3",
      "source": "2.0.0.53"
    }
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
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_RELAY",
      "field": "LISTEN"
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_RELAY",
      "field": "SENDER"
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_RELAY",
      "field": "SOURCE"
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_RELAY",
      "field": "DESTINATION"
    }
  },
  {
    "code": "INVALID_PROFILE",
    "reason": {
      "code": "INVALID_RELAY",
      "field": "DESTINATION_PORT"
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

export const importCandidates = [
  {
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
    },
    "nameSaved": true,
    "nameRepeated": false
  },
  {
    "profile": {
      "name": "Empty",
      "nic": null,
      "ipv4": null,
      "target": null,
      "ports": [],
      "expectedRate": null,
      "cameraId": null,
      "aliases": []
    },
    "nameSaved": false,
    "nameRepeated": true
  },
  {
    "profile": {
      "name": "Relay",
      "nic": null,
      "ipv4": null,
      "target": null,
      "ports": [
        20000
      ],
      "expectedRate": null,
      "cameraId": null,
      "aliases": [],
      "relay": {
        "listen": "192.168.1.77",
        "sender": "192.168.1.3",
        "source": "2.0.0.53",
        "destination": "2.0.0.5",
        "destinationPort": 20000
      }
    },
    "nameSaved": false,
    "nameRepeated": false
  }
] satisfies c.ImportCandidate[];

export const profileExport = {
  "folder": "/recordings",
  "file": "profiles.json"
} satisfies c.ProfileExport;

export const profileExportErrors = [
  {
    "code": "PROFILE_NOT_FOUND",
    "id": 9
  },
  {
    "code": "INVALID_NAME"
  }
] satisfies (c.StoreError | c.RecordingError)[];

export const maxImportBytes = 4194304 satisfies typeof c.MAX_IMPORT_BYTES;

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
  },
  {
    "code": "ALREADY_RECORDING"
  }
] satisfies c.SessionError[];

export const sessionStats = [
  {
    "sessionId": 7,
    "state": "RUNNING",
    "receivedPackets": 3,
    "receivedBytes": 60,
    "lastReceivedUnixMicros": null,
    "queueDrops": 0,
    "kernelDrops": null,
    "skippedFrames": null
  },
  {
    "sessionId": 7,
    "state": "PAUSED",
    "receivedPackets": 3,
    "receivedBytes": 60,
    "lastReceivedUnixMicros": null,
    "queueDrops": 0,
    "kernelDrops": null,
    "skippedFrames": null
  },
  {
    "sessionId": 7,
    "state": "STOPPED",
    "receivedPackets": 3,
    "receivedBytes": 60,
    "lastReceivedUnixMicros": 1797348170342920,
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
    "lastReceivedUnixMicros": 1797348170342920,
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
  "source": {
    "linkType": null,
    "snaplen": null,
    "clock": "APP"
  },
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
  "gaps": [
    {
      "fromMs": 20.5,
      "toMs": 30.5
    },
    {
      "fromMs": 90.5,
      "toMs": null
    }
  ],
  "recording": {
    "file": "stage.jsonl",
    "kind": "PAYLOADS",
    "state": "RECORDING",
    "records": 3,
    "bytes": 700,
    "maxBytes": 1000000000,
    "missed": 1
  },
  "relay": {
    "state": "RUNNING",
    "path": {
      "listen": "192.168.1.77:20000",
      "receiveInterface": "en7",
      "sender": "192.168.1.3",
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "sourcePort": 50123,
    "sent": 120,
    "sentBytes": 3480,
    "sendErrors": 0,
    "lastSendError": null,
    "filtered": 4,
    "queueDrops": 0
  },
  "stats": {
    "sessionId": 7,
    "state": "RUNNING",
    "receivedPackets": 3,
    "receivedBytes": 60,
    "lastReceivedUnixMicros": null,
    "queueDrops": 0,
    "kernelDrops": null,
    "skippedFrames": null
  },
  "metrics": {
    "reception": {
      "signal": "VALID_D1",
      "lastPacketAgeMs": 84.0,
      "validPackets": 1,
      "checksumErrors": 1,
      "otherPackets": 2
    },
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
        "gapEstimate": null,
        "pose": null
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
        },
        "pose": {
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
        },
        "pose": {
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
        },
        "pose": {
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
        }
      }
    ],
    "unattributedChecksumErrors": 0,
    "evictedStreams": 0,
    "untrackedPackets": 0
  }
} satisfies c.CaptureBatch;

export const sourceFacts = [
  {
    "linkType": null,
    "snaplen": null,
    "clock": "APP"
  },
  {
    "linkType": "ETHERNET",
    "snaplen": 262144,
    "clock": "KERNEL"
  },
  {
    "linkType": "LOOPBACK",
    "snaplen": 262144,
    "clock": "KERNEL"
  },
  {
    "linkType": "RAW_IP",
    "snaplen": 262144,
    "clock": "KERNEL"
  }
] satisfies c.SourceFacts[];

export const receptions = [
  {
    "signal": "WAITING",
    "lastPacketAgeMs": null,
    "validPackets": 1,
    "checksumErrors": 1,
    "otherPackets": 2
  },
  {
    "signal": "UDP_STOPPED",
    "lastPacketAgeMs": 1500.0,
    "validPackets": 1,
    "checksumErrors": 1,
    "otherPackets": 2
  },
  {
    "signal": "NO_VALID_D1",
    "lastPacketAgeMs": 84.0,
    "validPackets": 1,
    "checksumErrors": 1,
    "otherPackets": 2
  },
  {
    "signal": "VALID_D1",
    "lastPacketAgeMs": 84.0,
    "validPackets": 1,
    "checksumErrors": 1,
    "otherPackets": 2
  }
] satisfies c.Reception[];

export const relayRequests = [
  {
    "destination": "2.0.0.5",
    "destinationPort": 20000,
    "sender": "192.168.1.3",
    "source": "2.0.0.53"
  }
] satisfies c.RelayRequest[];

export const relayPlan = {
  "token": "00c0ffee00c0ffee",
  "expiresInSeconds": 60,
  "path": {
    "listen": "192.168.1.77:20000",
    "receiveInterface": "en7",
    "sender": "192.168.1.3",
    "interface": "en8",
    "source": "2.0.0.53",
    "destination": "2.0.0.5:20000"
  }
} satisfies c.RelayPlan;

export const relayErrors = [
  {
    "code": "NO_CAPTURE"
  },
  {
    "code": "PASSIVE_CAPTURE"
  },
  {
    "code": "LISTEN_ADDRESS_REQUIRED"
  },
  {
    "code": "INVALID_ADDRESS",
    "field": "SENDER"
  },
  {
    "code": "INVALID_PORT"
  },
  {
    "code": "NOT_UNICAST",
    "field": "DESTINATION"
  },
  {
    "code": "OWN_ADDRESS",
    "field": "DESTINATION",
    "interface": "en8"
  },
  {
    "code": "DESTINATION_IS_SENDER"
  },
  {
    "code": "ADDRESS_NOT_LOCAL",
    "address": "2.0.0.53"
  },
  {
    "code": "AMBIGUOUS_ADDRESS",
    "address": "2.0.0.53"
  },
  {
    "code": "ADAPTER_UNSUITABLE",
    "interface": "utun4",
    "kind": "VPN"
  },
  {
    "code": "LINK_DOWN",
    "interface": "en8"
  },
  {
    "code": "SUBNET_UNKNOWN",
    "interface": "en8"
  },
  {
    "code": "OUTSIDE_SUBNET"
  },
  {
    "code": "NOT_DIRECT"
  },
  {
    "code": "ADAPTERS_UNAVAILABLE",
    "reason": {
      "code": "INTERFACE_LIST_UNAVAILABLE"
    }
  },
  {
    "code": "ROUTE_UNAVAILABLE",
    "osError": 13
  },
  {
    "code": "PLAN_REQUIRED"
  },
  {
    "code": "PLAN_EXPIRED"
  },
  {
    "code": "PATH_CHANGED"
  },
  {
    "code": "ALREADY_RUNNING"
  },
  {
    "code": "GENERATOR_RUNNING"
  },
  {
    "code": "ADAPTER_BUSY"
  },
  {
    "code": "SOCKET_FAILED",
    "osError": null
  },
  {
    "code": "WORKER_FAILED"
  },
  {
    "code": "INVALID_ADDRESS",
    "field": "SOURCE"
  }
] satisfies c.RelayError[];

export const relayStates = [
  {
    "state": "RUNNING",
    "path": {
      "listen": "192.168.1.77:20000",
      "receiveInterface": "en7",
      "sender": "192.168.1.3",
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "sourcePort": 50123,
    "sent": 120,
    "sentBytes": 3480,
    "sendErrors": 0,
    "lastSendError": null,
    "filtered": 4,
    "queueDrops": 0
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "REQUESTED"
    },
    "path": {
      "listen": "192.168.1.77:20000",
      "receiveInterface": "en7",
      "sender": "192.168.1.3",
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "sourcePort": 50123,
    "sent": 120,
    "sentBytes": 3480,
    "sendErrors": 0,
    "lastSendError": null,
    "filtered": 4,
    "queueDrops": 0
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "CAPTURE_ENDED"
    },
    "path": {
      "listen": "192.168.1.77:20000",
      "receiveInterface": "en7",
      "sender": "192.168.1.3",
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "sourcePort": 50123,
    "sent": 120,
    "sentBytes": 3480,
    "sendErrors": 0,
    "lastSendError": null,
    "filtered": 4,
    "queueDrops": 0
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "ADAPTER_CHANGE"
    },
    "path": {
      "listen": "192.168.1.77:20000",
      "receiveInterface": "en7",
      "sender": "192.168.1.3",
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "sourcePort": 50123,
    "sent": 120,
    "sentBytes": 3480,
    "sendErrors": 0,
    "lastSendError": null,
    "filtered": 4,
    "queueDrops": 0
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "PATH_LOST",
      "error": {
        "code": "ADDRESS_NOT_LOCAL",
        "address": "2.0.0.53"
      }
    },
    "path": {
      "listen": "192.168.1.77:20000",
      "receiveInterface": "en7",
      "sender": "192.168.1.3",
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "sourcePort": 50123,
    "sent": 120,
    "sentBytes": 3480,
    "sendErrors": 0,
    "lastSendError": null,
    "filtered": 4,
    "queueDrops": 0
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "WORKER_FAILED"
    },
    "path": {
      "listen": "192.168.1.77:20000",
      "receiveInterface": "en7",
      "sender": "192.168.1.3",
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "sourcePort": 50123,
    "sent": 120,
    "sentBytes": 3480,
    "sendErrors": 2,
    "lastSendError": 65,
    "filtered": 4,
    "queueDrops": 1
  }
] satisfies c.RelayStatus[];

export const portOwners = [
  {
    "pid": 4711,
    "name": "Receiver"
  },
  {
    "pid": 4711,
    "name": null
  }
] satisfies c.PortOwner[];

export const generatorRequests = [
  {
    "destination": "2.0.0.5",
    "destinationPort": 20000,
    "signal": {
      "cameraId": 7,
      "focusRaw": 2000,
      "panDeg": 90,
      "pattern": {
        "axis": "PAN",
        "kind": "AXIS",
        "periodSeconds": 4,
        "travel": -20.5
      },
      "rate": 59.94,
      "rollDeg": 2.25,
      "seconds": 60,
      "tiltDeg": -45.5,
      "xMm": 1234.5,
      "yMm": -567.75,
      "zMm": 1500.125,
      "zoomRaw": 1000
    },
    "source": "2.0.0.53"
  },
  {
    "destination": "2.0.0.5",
    "destinationPort": 20000,
    "signal": {
      "cameraId": 7,
      "focusRaw": 2000,
      "panDeg": 90,
      "pattern": {
        "kind": "FIXED"
      },
      "rate": 59.94,
      "rollDeg": 2.25,
      "seconds": 60,
      "tiltDeg": -45.5,
      "xMm": 1234.5,
      "yMm": -567.75,
      "zMm": 1500.125,
      "zoomRaw": 1000
    },
    "source": "2.0.0.53"
  },
  {
    "destination": "2.0.0.5",
    "destinationPort": 20000,
    "signal": {
      "cameraId": 7,
      "focusRaw": 2000,
      "panDeg": 90,
      "pattern": {
        "kind": "ZOOM_FOCUS",
        "periodSeconds": 2.5,
        "travel": 4000
      },
      "rate": 59.94,
      "rollDeg": 2.25,
      "seconds": 60,
      "tiltDeg": -45.5,
      "xMm": 1234.5,
      "yMm": -567.75,
      "zMm": 1500.125,
      "zoomRaw": 1000
    },
    "source": "2.0.0.53"
  }
] satisfies c.GeneratorRequest[];

export const generatorPlans = [
  {
    "token": "00c0ffee00c0ffee",
    "expiresInSeconds": 60,
    "path": {
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "signal": {
      "values": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 1000,
        "focusRaw": 2000
      },
      "pattern": {
        "kind": "AXIS",
        "axis": "PAN",
        "travel": -20.5,
        "periodSeconds": 4.0
      },
      "rate": 59.94,
      "seconds": 60,
      "packets": 3597
    }
  },
  {
    "token": "00c0ffee00c0ffee",
    "expiresInSeconds": 60,
    "path": {
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "signal": {
      "values": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 1000,
        "focusRaw": 2000
      },
      "pattern": {
        "kind": "FIXED"
      },
      "rate": 59.94,
      "seconds": 60,
      "packets": 3597
    }
  },
  {
    "token": "00c0ffee00c0ffee",
    "expiresInSeconds": 60,
    "path": {
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "signal": {
      "values": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 1000,
        "focusRaw": 2000
      },
      "pattern": {
        "kind": "ZOOM_FOCUS",
        "travel": 4000,
        "periodSeconds": 2.5
      },
      "rate": 59.94,
      "seconds": 60,
      "packets": 3597
    }
  }
] satisfies c.GeneratorPlan[];

export const generatorErrors = [
  {
    "code": "RELAY_RUNNING"
  },
  {
    "code": "VALUE_OUT_OF_RANGE",
    "field": "CAMERA_ID"
  },
  {
    "code": "VALUE_OUT_OF_RANGE",
    "field": "PAN"
  },
  {
    "code": "VALUE_OUT_OF_RANGE",
    "field": "TILT"
  },
  {
    "code": "VALUE_OUT_OF_RANGE",
    "field": "ROLL"
  },
  {
    "code": "VALUE_OUT_OF_RANGE",
    "field": "X"
  },
  {
    "code": "VALUE_OUT_OF_RANGE",
    "field": "Y"
  },
  {
    "code": "VALUE_OUT_OF_RANGE",
    "field": "Z"
  },
  {
    "code": "VALUE_OUT_OF_RANGE",
    "field": "ZOOM"
  },
  {
    "code": "VALUE_OUT_OF_RANGE",
    "field": "FOCUS"
  },
  {
    "code": "INVALID_RATE"
  },
  {
    "code": "INVALID_DURATION"
  },
  {
    "code": "INVALID_PERIOD"
  },
  {
    "code": "OUTSIDE_SUBNET"
  }
] satisfies c.GeneratorError[];

export const generatorStates = [
  {
    "state": "RUNNING",
    "path": {
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "signal": {
      "values": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 1000,
        "focusRaw": 2000
      },
      "pattern": {
        "kind": "AXIS",
        "axis": "PAN",
        "travel": -20.5,
        "periodSeconds": 4.0
      },
      "rate": 59.94,
      "seconds": 60,
      "packets": 3597
    },
    "sourcePort": 50123,
    "startedUnixMicros": 1797000000000000,
    "endedUnixMicros": null,
    "sent": 718,
    "sendErrors": 0,
    "skipped": 2
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "REQUESTED"
    },
    "path": {
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "signal": {
      "values": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 1000,
        "focusRaw": 2000
      },
      "pattern": {
        "kind": "AXIS",
        "axis": "PAN",
        "travel": -20.5,
        "periodSeconds": 4.0
      },
      "rate": 59.94,
      "seconds": 60,
      "packets": 3597
    },
    "sourcePort": 50123,
    "startedUnixMicros": 1797000000000000,
    "endedUnixMicros": 1797000012000000,
    "sent": 718,
    "sendErrors": 0,
    "skipped": 2
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "COMPLETED"
    },
    "path": {
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "signal": {
      "values": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 1000,
        "focusRaw": 2000
      },
      "pattern": {
        "kind": "AXIS",
        "axis": "PAN",
        "travel": -20.5,
        "periodSeconds": 4.0
      },
      "rate": 59.94,
      "seconds": 60,
      "packets": 3597
    },
    "sourcePort": 50123,
    "startedUnixMicros": 1797000000000000,
    "endedUnixMicros": 1797000012000000,
    "sent": 718,
    "sendErrors": 0,
    "skipped": 2
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "PAGE_CLOSED"
    },
    "path": {
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "signal": {
      "values": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 1000,
        "focusRaw": 2000
      },
      "pattern": {
        "kind": "AXIS",
        "axis": "PAN",
        "travel": -20.5,
        "periodSeconds": 4.0
      },
      "rate": 59.94,
      "seconds": 60,
      "packets": 3597
    },
    "sourcePort": 50123,
    "startedUnixMicros": 1797000000000000,
    "endedUnixMicros": 1797000012000000,
    "sent": 718,
    "sendErrors": 0,
    "skipped": 2
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "ADAPTER_CHANGE"
    },
    "path": {
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "signal": {
      "values": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 1000,
        "focusRaw": 2000
      },
      "pattern": {
        "kind": "AXIS",
        "axis": "PAN",
        "travel": -20.5,
        "periodSeconds": 4.0
      },
      "rate": 59.94,
      "seconds": 60,
      "packets": 3597
    },
    "sourcePort": 50123,
    "startedUnixMicros": 1797000000000000,
    "endedUnixMicros": 1797000012000000,
    "sent": 718,
    "sendErrors": 0,
    "skipped": 2
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "PATH_LOST",
      "error": {
        "code": "ADDRESS_NOT_LOCAL",
        "address": "2.0.0.53"
      }
    },
    "path": {
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "signal": {
      "values": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 1000,
        "focusRaw": 2000
      },
      "pattern": {
        "kind": "AXIS",
        "axis": "PAN",
        "travel": -20.5,
        "periodSeconds": 4.0
      },
      "rate": 59.94,
      "seconds": 60,
      "packets": 3597
    },
    "sourcePort": 50123,
    "startedUnixMicros": 1797000000000000,
    "endedUnixMicros": 1797000012000000,
    "sent": 718,
    "sendErrors": 0,
    "skipped": 2
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "SEND_FAILED",
      "osError": 65
    },
    "path": {
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "signal": {
      "values": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 1000,
        "focusRaw": 2000
      },
      "pattern": {
        "kind": "AXIS",
        "axis": "PAN",
        "travel": -20.5,
        "periodSeconds": 4.0
      },
      "rate": 59.94,
      "seconds": 60,
      "packets": 3597
    },
    "sourcePort": 50123,
    "startedUnixMicros": 1797000000000000,
    "endedUnixMicros": 1797000012000000,
    "sent": 718,
    "sendErrors": 1,
    "skipped": 2
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "INTERRUPTED"
    },
    "path": {
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "signal": {
      "values": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 1000,
        "focusRaw": 2000
      },
      "pattern": {
        "kind": "AXIS",
        "axis": "PAN",
        "travel": -20.5,
        "periodSeconds": 4.0
      },
      "rate": 59.94,
      "seconds": 60,
      "packets": 3597
    },
    "sourcePort": 50123,
    "startedUnixMicros": 1797000000000000,
    "endedUnixMicros": 1797000012000000,
    "sent": 718,
    "sendErrors": 0,
    "skipped": 2
  },
  {
    "state": "STOPPED",
    "reason": {
      "code": "WORKER_FAILED"
    },
    "path": {
      "interface": "en8",
      "source": "2.0.0.53",
      "destination": "2.0.0.5:20000"
    },
    "signal": {
      "values": {
        "cameraId": 7,
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 1000,
        "focusRaw": 2000
      },
      "pattern": {
        "kind": "AXIS",
        "axis": "PAN",
        "travel": -20.5,
        "periodSeconds": 4.0
      },
      "rate": 59.94,
      "seconds": 60,
      "packets": 3597
    },
    "sourcePort": 50123,
    "startedUnixMicros": 1797000000000000,
    "endedUnixMicros": 1797000012000000,
    "sent": 718,
    "sendErrors": 0,
    "skipped": 2
  }
] satisfies c.GeneratorStatus[];

export const recordingStatuses = [
  {
    "file": "stage.jsonl",
    "kind": "PAYLOADS",
    "state": "RECORDING",
    "records": 3,
    "bytes": 700,
    "maxBytes": 1000000000,
    "missed": 1
  },
  {
    "file": "stage.jsonl",
    "kind": "PAYLOADS",
    "state": "STOPPED",
    "records": 3,
    "bytes": 700,
    "maxBytes": 1000000000,
    "missed": 1
  },
  {
    "file": "stage.jsonl",
    "kind": "PAYLOADS",
    "state": "SIZE_LIMIT_REACHED",
    "records": 3,
    "bytes": 700,
    "maxBytes": 1000000000,
    "missed": 1
  },
  {
    "file": "stage.jsonl",
    "kind": "PAYLOADS",
    "state": "FAILED",
    "error": {
      "code": "STORAGE_FULL"
    },
    "records": 3,
    "bytes": 700,
    "maxBytes": 1000000000,
    "missed": 1
  }
] satisfies c.RecordingStatus[];

export const recordingErrors = [
  {
    "code": "INVALID_NAME"
  },
  {
    "code": "NAME_TAKEN",
    "file": "stage.jsonl"
  },
  {
    "code": "INVALID_SIZE_LIMIT"
  },
  {
    "code": "ALREADY_RECORDING"
  },
  {
    "code": "NOT_RECORDING"
  },
  {
    "code": "RECORDING_NOT_FOUND"
  },
  {
    "code": "STILL_RECORDING"
  },
  {
    "code": "RECORDING_INVALID"
  },
  {
    "code": "NOT_A_DIAGNOSIS"
  },
  {
    "code": "UNSUPPORTED_DIAGNOSIS",
    "found": 3
  },
  {
    "code": "DIAGNOSIS_DAMAGED"
  },
  {
    "code": "INVALID_EVENTS"
  },
  {
    "code": "FILE_TOO_LARGE",
    "maxBytes": 4194304
  },
  {
    "code": "STORAGE_FULL"
  },
  {
    "code": "STORAGE_FAILED",
    "osError": 1
  }
] satisfies c.RecordingError[];

export const recordingList = {
  "folder": "/recordings",
  "files": [
    {
      "file": "stage.pcap",
      "kind": "PCAP",
      "bytes": 700,
      "modifiedUnixMillis": 1797348170342,
      "active": true,
      "diagnosis": false
    },
    {
      "file": "stage.jsonl",
      "kind": "PAYLOADS",
      "bytes": 700,
      "modifiedUnixMillis": 1797348170342,
      "active": false,
      "diagnosis": false
    },
    {
      "file": "stage.csv",
      "kind": "CSV",
      "bytes": 700,
      "modifiedUnixMillis": 1797348170342,
      "active": false,
      "diagnosis": false
    },
    {
      "file": "stage.json",
      "kind": "JSON",
      "bytes": 700,
      "modifiedUnixMillis": 1797348170342,
      "active": false,
      "diagnosis": false
    },
    {
      "file": "diagnosis-20261226-101500.json",
      "kind": "JSON",
      "bytes": 700,
      "modifiedUnixMillis": 1797348170342,
      "active": false,
      "diagnosis": true
    }
  ]
} satisfies c.RecordingList;

export const exportFormats = [
  "CSV",
  "JSON"
] satisfies c.ExportFormat[];

export const exports = [
  {
    "file": "stage.csv",
    "packets": 3,
    "skippedFrames": null,
    "incomplete": false
  },
  {
    "file": "stage.csv",
    "packets": 3,
    "skippedFrames": {
      "fragmented": 0,
      "truncated": 0,
      "malformed": 0,
      "ipv6": 0,
      "otherProtocol": 0
    },
    "incomplete": false
  }
] satisfies c.Exported[];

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
    "code": "INVALID_PORTS",
    "reason": {
      "code": "NO_PORTS"
    }
  },
  {
    "code": "INVALID_PORTS",
    "reason": {
      "code": "TOO_MANY_PORTS",
      "limit": 8
    }
  },
  {
    "code": "INVALID_PORTS",
    "reason": {
      "code": "INVALID_PORT",
      "port": 0
    }
  },
  {
    "code": "INVALID_PORTS",
    "reason": {
      "code": "DUPLICATE_PORT",
      "port": 80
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

export const pingRequests = [
  {
    "address": "2.0.0.5",
    "interface": "en7"
  }
] satisfies c.PingRequest[];

export const pingOffer = {
  "token": "00c0ffee00c0ffee",
  "interface": "en7",
  "address": "2.0.0.5",
  "expiresInSeconds": 60
} satisfies c.PingOffer;

export const pingReports = [
  {
    "scanId": 1,
    "interface": "en7",
    "address": "2.0.0.5",
    "state": "RUNNING",
    "sent": 1,
    "replied": 0,
    "rtt": null,
    "samples": []
  },
  {
    "scanId": 1,
    "interface": "en7",
    "address": "2.0.0.5",
    "state": "CANCELLED",
    "sent": 5,
    "replied": 3,
    "rtt": {
      "minMs": 2.0,
      "avgMs": 5.0,
      "maxMs": 9.0
    },
    "samples": [
      {
        "atMs": 0.0,
        "unixMicros": 1797348170342920,
        "status": "REPLIED",
        "rttMs": 2.0
      },
      {
        "atMs": 1000.0,
        "unixMicros": 1797348171342920,
        "status": "REPLIED",
        "rttMs": 4.0
      },
      {
        "atMs": 2000.0,
        "unixMicros": 1797348172342920,
        "status": "NO_REPLY"
      },
      {
        "atMs": 3000.0,
        "unixMicros": 1797348173342920,
        "status": "SEND_FAILED",
        "osError": 64
      },
      {
        "atMs": 4000.0,
        "unixMicros": 1797348174342920,
        "status": "REPLIED",
        "rttMs": 9.0
      },
      {
        "atMs": 5000.0,
        "unixMicros": 1797348175342920,
        "status": "INTERRUPTED"
      }
    ]
  },
  {
    "scanId": 1,
    "interface": "en7",
    "address": "2.0.0.5",
    "state": "FAILED",
    "error": {
      "code": "NOT_DIRECT",
      "address": "2.0.0.5"
    },
    "sent": 0,
    "replied": 0,
    "rtt": null,
    "samples": []
  }
] satisfies c.PingReport[];

export const tcpRequests = [
  {
    "address": "2.0.0.5",
    "interface": "en7",
    "ports": [
      80,
      22
    ]
  }
] satisfies c.TcpRequest[];

export const tcpOffer = {
  "token": "00c0ffee00c0ffee",
  "interface": "en7",
  "address": "2.0.0.5",
  "ports": [
    80,
    22,
    8080,
    3000,
    5000,
    6000
  ],
  "expiresInSeconds": 60
} satisfies c.TcpOffer;

export const tcpReports = [
  {
    "scanId": 1,
    "interface": "en7",
    "address": "2.0.0.5",
    "state": "RUNNING",
    "ports": [
      80,
      22,
      8080,
      3000,
      5000,
      6000
    ],
    "results": []
  },
  {
    "scanId": 1,
    "interface": "en7",
    "address": "2.0.0.5",
    "state": "CANCELLED",
    "ports": [
      80,
      22,
      8080,
      3000,
      5000,
      6000
    ],
    "results": [
      {
        "port": 80,
        "status": "OPEN",
        "unixMicros": 1797348170342920
      },
      {
        "port": 22,
        "status": "REFUSED",
        "unixMicros": 1797348170342920
      },
      {
        "port": 8080,
        "status": "TIMED_OUT",
        "unixMicros": 1797348170342920
      },
      {
        "port": 3000,
        "status": "UNREACHABLE",
        "osError": 65,
        "unixMicros": 1797348170342920
      },
      {
        "port": 5000,
        "status": "FAILED",
        "osError": null,
        "unixMicros": 1797348170342920
      },
      {
        "port": 6000,
        "status": "NOT_CHECKED",
        "unixMicros": 1797348170342920
      }
    ]
  }
] satisfies c.TcpReport[];

export const changeRequests = [
  {
    "interface": "en7",
    "settings": {
      "method": "DHCP"
    }
  },
  {
    "interface": "en7",
    "settings": {
      "address": "10.20.0.5/16",
      "method": "STATIC",
      "router": null
    }
  }
] satisfies c.ChangeRequest[];

export const changePlans = [
  {
    "token": "00c0ffee00c0ffee",
    "expiresInSeconds": 60,
    "kind": "CHANGE",
    "adapter": {
      "interface": "en7",
      "fingerprint": "ethernet/02:00:00:00:00:01",
      "serviceId": "8D6C"
    },
    "serviceName": "USB LAN",
    "before": {
      "settings": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": false,
      "dhcpLease": false
    },
    "desired": {
      "method": "STATIC",
      "address": "10.20.0.5/16",
      "router": null
    },
    "defaultRoute": "MAY_BE_REMOVED",
    "warnings": [
      {
        "code": "DNS_MAY_CHANGE"
      },
      {
        "code": "PUBLIC_ADDRESS"
      },
      {
        "code": "SAVED_SUBNET_OVERLAP",
        "service": "Dock LAN"
      },
      {
        "code": "SUBNET_OVERLAP",
        "interface": "en0"
      },
      {
        "code": "REMOTE_SESSION_UNKNOWN"
      }
    ]
  },
  {
    "token": "00c0ffee00c0ffee",
    "expiresInSeconds": 60,
    "kind": "CHANGE",
    "adapter": {
      "interface": "en7",
      "fingerprint": "ethernet/02:00:00:00:00:01",
      "serviceId": "8D6C"
    },
    "serviceName": "USB LAN",
    "before": {
      "settings": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": false,
      "dhcpLease": false
    },
    "desired": {
      "method": "DHCP",
      "clientId": "rack 4"
    },
    "defaultRoute": "MAY_CHANGE",
    "warnings": []
  },
  {
    "token": "00c0ffee00c0ffee",
    "expiresInSeconds": 60,
    "kind": "RECOVERY",
    "adapter": {
      "interface": "en7",
      "fingerprint": "ethernet/02:00:00:00:00:01",
      "serviceId": "8D6C"
    },
    "serviceName": "USB LAN",
    "before": {
      "settings": null,
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": null,
      "defaultRoute": false,
      "dhcpLease": null
    },
    "desired": {
      "method": "STATIC",
      "address": "2.0.0.10/24",
      "router": "2.0.0.1"
    },
    "defaultRoute": "MAY_BE_ADDED",
    "warnings": []
  },
  {
    "token": "00c0ffee00c0ffee",
    "expiresInSeconds": 60,
    "kind": "RECOVERY",
    "adapter": {
      "interface": "en7",
      "fingerprint": "ethernet/02:00:00:00:00:01",
      "serviceId": "8D6C"
    },
    "serviceName": "USB LAN",
    "before": {
      "settings": null,
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": null,
      "defaultRoute": false,
      "dhcpLease": null
    },
    "desired": {
      "method": "STATIC",
      "address": "10.20.0.5/16",
      "router": null
    },
    "defaultRoute": null,
    "warnings": []
  }
] satisfies c.ChangePlan[];

export const changeErrors = [
  {
    "code": "INVALID_ADDRESS",
    "reason": {
      "code": "UNUSABLE_HOST"
    }
  },
  {
    "code": "INVALID_ROUTER"
  },
  {
    "code": "STATE_UNAVAILABLE",
    "reason": {
      "code": "NETWORK_STATE_UNAVAILABLE"
    }
  },
  {
    "code": "ADAPTER_NOT_FOUND"
  },
  {
    "code": "NOT_ETHERNET",
    "kind": "WIFI"
  },
  {
    "code": "NO_IDENTITY"
  },
  {
    "code": "LINK_NOT_UP",
    "link": "DOWN"
  },
  {
    "code": "AMBIGUOUS_SERVICE",
    "enabled": 2
  },
  {
    "code": "SEVERAL_ADDRESSES"
  },
  {
    "code": "UNSUPPORTED_SETTINGS"
  },
  {
    "code": "SETTINGS_NOT_IN_USE"
  },
  {
    "code": "REMOTE_SESSION"
  },
  {
    "code": "SUBNET_OVERLAP",
    "interface": "en0"
  },
  {
    "code": "NO_CHANGE"
  },
  {
    "code": "PLAN_REQUIRED"
  },
  {
    "code": "PLAN_EXPIRED"
  },
  {
    "code": "DEFAULT_ROUTE_APPROVAL_REQUIRED"
  },
  {
    "code": "ADAPTER_CHANGED"
  },
  {
    "code": "STALE_PLAN"
  },
  {
    "code": "REFUSED",
    "reason": "PERMISSION_DENIED"
  },
  {
    "code": "REFUSED",
    "reason": "SETTINGS_BUSY"
  },
  {
    "code": "REFUSED",
    "reason": "ADAPTER_CHANGED"
  },
  {
    "code": "SNAPSHOT_FAILED",
    "reason": {
      "code": "STORAGE_FULL"
    }
  },
  {
    "code": "RECOVERY_PENDING"
  },
  {
    "code": "NOTHING_TO_RECOVER"
  },
  {
    "code": "RECORD_UNAVAILABLE",
    "reason": {
      "code": "STORE_IN_USE"
    }
  },
  {
    "code": "RECORD_UNAVAILABLE",
    "reason": {
      "code": "UNSUPPORTED_VERSION",
      "found": 2
    }
  },
  {
    "code": "RECORD_UNAVAILABLE",
    "reason": {
      "code": "STORAGE_FAILED",
      "osError": 1001
    }
  }
] satisfies c.ChangeCommandError[];

export const changeFailures = [
  {
    "code": "REFUSED",
    "reason": "SETTINGS_BUSY"
  },
  {
    "code": "WRITE_FAILED",
    "osError": 1001
  },
  {
    "code": "ADAPTER_LOST"
  },
  {
    "code": "STATE_UNAVAILABLE",
    "reason": {
      "code": "NETWORK_STATE_UNAVAILABLE"
    }
  },
  {
    "code": "NOT_SAVED"
  },
  {
    "code": "NOT_IN_USE"
  },
  {
    "code": "ORIGINAL_AFFECTED"
  },
  {
    "code": "CHANGED_ELSEWHERE"
  }
] satisfies c.ChangeFailure[];

export const changeReports = [
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "STATIC_IN_USE",
    "observed": {
      "settings": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": false,
      "dhcpLease": false
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "DHCP_WITH_LEASE",
    "observed": {
      "settings": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": false,
      "dhcpLease": false
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "DHCP_WITHOUT_LEASE",
    "observed": {
      "settings": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": false,
      "dhcpLease": false
    },
    "recordError": {
      "code": "STORAGE_FULL"
    }
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "NOT_APPLIED",
    "cause": {
      "code": "WRITE_FAILED",
      "osError": 1001
    },
    "observed": {
      "settings": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": false,
      "dhcpLease": false
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "FAILED",
    "cause": {
      "code": "NOT_IN_USE"
    },
    "rollback": {
      "status": "VERIFIED"
    },
    "observed": {
      "settings": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": false,
      "dhcpLease": false
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "FAILED",
    "cause": {
      "code": "NOT_IN_USE"
    },
    "rollback": {
      "status": "FAILED",
      "cause": {
        "code": "NOT_SAVED"
      }
    },
    "observed": {
      "settings": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": false,
      "dhcpLease": false
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "FAILED",
    "cause": {
      "code": "NOT_IN_USE"
    },
    "rollback": {
      "status": "UNKNOWN",
      "cause": {
        "code": "ADAPTER_LOST"
      }
    },
    "observed": {
      "settings": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": false,
      "dhcpLease": false
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "RECOVERY",
    "result": {
      "status": "VERIFIED"
    },
    "observed": {
      "settings": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": false,
      "dhcpLease": false
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "RECOVERY",
    "result": {
      "status": "FAILED",
      "cause": {
        "code": "NOT_SAVED"
      }
    },
    "observed": {
      "settings": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": false,
      "dhcpLease": false
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "RECOVERY",
    "result": {
      "status": "UNKNOWN",
      "cause": {
        "code": "ADAPTER_LOST"
      }
    },
    "observed": {
      "settings": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "addresses": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ],
      "gateway": "2.0.0.1",
      "defaultRoute": false,
      "dhcpLease": false
    },
    "recordError": null
  }
] satisfies c.ChangeReport[];

export const changeStates = [
  {
    "recovery": {
      "record": {
        "transactionId": "00c0ffee00c0ffee",
        "unixMillis": 1797348170342,
        "state": "PENDING",
        "adapter": {
          "interface": "en7",
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "serviceId": "8D6C"
        },
        "serviceName": "USB LAN",
        "original": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "before": {
          "settings": {
            "method": "STATIC",
            "address": "2.0.0.10/24",
            "router": "2.0.0.1"
          },
          "addresses": [
            {
              "address": "2.0.0.10",
              "prefix": 24
            }
          ],
          "gateway": "2.0.0.1",
          "defaultRoute": false,
          "dhcpLease": false
        },
        "desired": {
          "method": "STATIC",
          "address": "10.20.0.5/16",
          "router": null
        }
      },
      "current": "ORIGINAL"
    },
    "lastChange": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "PENDING",
      "adapter": {
        "interface": "en7",
        "fingerprint": "ethernet/02:00:00:00:00:01",
        "serviceId": "8D6C"
      },
      "serviceName": "USB LAN",
      "original": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "before": {
        "settings": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "addresses": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "gateway": "2.0.0.1",
        "defaultRoute": false,
        "dhcpLease": false
      },
      "desired": {
        "method": "STATIC",
        "address": "10.20.0.5/16",
        "router": null
      }
    },
    "damagedRecord": null
  },
  {
    "recovery": {
      "record": {
        "transactionId": "00c0ffee00c0ffee",
        "unixMillis": 1797348170342,
        "state": "PENDING",
        "adapter": {
          "interface": "en7",
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "serviceId": "8D6C"
        },
        "serviceName": "USB LAN",
        "original": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "before": {
          "settings": {
            "method": "STATIC",
            "address": "2.0.0.10/24",
            "router": "2.0.0.1"
          },
          "addresses": [
            {
              "address": "2.0.0.10",
              "prefix": 24
            }
          ],
          "gateway": "2.0.0.1",
          "defaultRoute": false,
          "dhcpLease": false
        },
        "desired": {
          "method": "STATIC",
          "address": "10.20.0.5/16",
          "router": null
        }
      },
      "current": "DESIRED"
    },
    "lastChange": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "PENDING",
      "adapter": {
        "interface": "en7",
        "fingerprint": "ethernet/02:00:00:00:00:01",
        "serviceId": "8D6C"
      },
      "serviceName": "USB LAN",
      "original": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "before": {
        "settings": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "addresses": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "gateway": "2.0.0.1",
        "defaultRoute": false,
        "dhcpLease": false
      },
      "desired": {
        "method": "STATIC",
        "address": "10.20.0.5/16",
        "router": null
      }
    },
    "damagedRecord": null
  },
  {
    "recovery": {
      "record": {
        "transactionId": "00c0ffee00c0ffee",
        "unixMillis": 1797348170342,
        "state": "PENDING",
        "adapter": {
          "interface": "en7",
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "serviceId": "8D6C"
        },
        "serviceName": "USB LAN",
        "original": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "before": {
          "settings": {
            "method": "STATIC",
            "address": "2.0.0.10/24",
            "router": "2.0.0.1"
          },
          "addresses": [
            {
              "address": "2.0.0.10",
              "prefix": 24
            }
          ],
          "gateway": "2.0.0.1",
          "defaultRoute": false,
          "dhcpLease": false
        },
        "desired": {
          "method": "STATIC",
          "address": "10.20.0.5/16",
          "router": null
        }
      },
      "current": "OTHER"
    },
    "lastChange": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "PENDING",
      "adapter": {
        "interface": "en7",
        "fingerprint": "ethernet/02:00:00:00:00:01",
        "serviceId": "8D6C"
      },
      "serviceName": "USB LAN",
      "original": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "before": {
        "settings": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "addresses": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "gateway": "2.0.0.1",
        "defaultRoute": false,
        "dhcpLease": false
      },
      "desired": {
        "method": "STATIC",
        "address": "10.20.0.5/16",
        "router": null
      }
    },
    "damagedRecord": null
  },
  {
    "recovery": {
      "record": {
        "transactionId": "00c0ffee00c0ffee",
        "unixMillis": 1797348170342,
        "state": "PENDING",
        "adapter": {
          "interface": "en7",
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "serviceId": "8D6C"
        },
        "serviceName": "USB LAN",
        "original": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "before": {
          "settings": {
            "method": "STATIC",
            "address": "2.0.0.10/24",
            "router": "2.0.0.1"
          },
          "addresses": [
            {
              "address": "2.0.0.10",
              "prefix": 24
            }
          ],
          "gateway": "2.0.0.1",
          "defaultRoute": false,
          "dhcpLease": false
        },
        "desired": {
          "method": "STATIC",
          "address": "10.20.0.5/16",
          "router": null
        }
      },
      "current": "ADAPTER_MISSING"
    },
    "lastChange": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "PENDING",
      "adapter": {
        "interface": "en7",
        "fingerprint": "ethernet/02:00:00:00:00:01",
        "serviceId": "8D6C"
      },
      "serviceName": "USB LAN",
      "original": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "before": {
        "settings": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "addresses": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "gateway": "2.0.0.1",
        "defaultRoute": false,
        "dhcpLease": false
      },
      "desired": {
        "method": "STATIC",
        "address": "10.20.0.5/16",
        "router": null
      }
    },
    "damagedRecord": null
  },
  {
    "recovery": {
      "record": {
        "transactionId": "00c0ffee00c0ffee",
        "unixMillis": 1797348170342,
        "state": "PENDING",
        "adapter": {
          "interface": "en7",
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "serviceId": "8D6C"
        },
        "serviceName": "USB LAN",
        "original": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "before": {
          "settings": {
            "method": "STATIC",
            "address": "2.0.0.10/24",
            "router": "2.0.0.1"
          },
          "addresses": [
            {
              "address": "2.0.0.10",
              "prefix": 24
            }
          ],
          "gateway": "2.0.0.1",
          "defaultRoute": false,
          "dhcpLease": false
        },
        "desired": {
          "method": "STATIC",
          "address": "10.20.0.5/16",
          "router": null
        }
      },
      "current": "UNKNOWN"
    },
    "lastChange": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "PENDING",
      "adapter": {
        "interface": "en7",
        "fingerprint": "ethernet/02:00:00:00:00:01",
        "serviceId": "8D6C"
      },
      "serviceName": "USB LAN",
      "original": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "before": {
        "settings": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "addresses": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "gateway": "2.0.0.1",
        "defaultRoute": false,
        "dhcpLease": false
      },
      "desired": {
        "method": "STATIC",
        "address": "10.20.0.5/16",
        "router": null
      }
    },
    "damagedRecord": null
  },
  {
    "recovery": null,
    "lastChange": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "APPLIED",
      "adapter": {
        "interface": "en7",
        "fingerprint": "ethernet/02:00:00:00:00:01",
        "serviceId": "8D6C"
      },
      "serviceName": "USB LAN",
      "original": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "before": {
        "settings": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "addresses": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "gateway": "2.0.0.1",
        "defaultRoute": false,
        "dhcpLease": false
      },
      "desired": {
        "method": "STATIC",
        "address": "10.20.0.5/16",
        "router": null
      }
    },
    "damagedRecord": "/adapter-change.damaged-1.json"
  },
  {
    "recovery": null,
    "lastChange": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "NOT_APPLIED",
      "adapter": {
        "interface": "en7",
        "fingerprint": "ethernet/02:00:00:00:00:01",
        "serviceId": "8D6C"
      },
      "serviceName": "USB LAN",
      "original": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "before": {
        "settings": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "addresses": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "gateway": "2.0.0.1",
        "defaultRoute": false,
        "dhcpLease": false
      },
      "desired": {
        "method": "STATIC",
        "address": "10.20.0.5/16",
        "router": null
      }
    },
    "damagedRecord": "/adapter-change.damaged-1.json"
  },
  {
    "recovery": null,
    "lastChange": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "RESTORED",
      "adapter": {
        "interface": "en7",
        "fingerprint": "ethernet/02:00:00:00:00:01",
        "serviceId": "8D6C"
      },
      "serviceName": "USB LAN",
      "original": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "before": {
        "settings": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "addresses": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "gateway": "2.0.0.1",
        "defaultRoute": false,
        "dhcpLease": false
      },
      "desired": {
        "method": "STATIC",
        "address": "10.20.0.5/16",
        "router": null
      }
    },
    "damagedRecord": "/adapter-change.damaged-1.json"
  },
  {
    "recovery": null,
    "lastChange": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "DISMISSED",
      "adapter": {
        "interface": "en7",
        "fingerprint": "ethernet/02:00:00:00:00:01",
        "serviceId": "8D6C"
      },
      "serviceName": "USB LAN",
      "original": {
        "method": "STATIC",
        "address": "2.0.0.10/24",
        "router": "2.0.0.1"
      },
      "before": {
        "settings": {
          "method": "STATIC",
          "address": "2.0.0.10/24",
          "router": "2.0.0.1"
        },
        "addresses": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "gateway": "2.0.0.1",
        "defaultRoute": false,
        "dhcpLease": false
      },
      "desired": {
        "method": "STATIC",
        "address": "10.20.0.5/16",
        "router": null
      }
    },
    "damagedRecord": "/adapter-change.damaged-1.json"
  }
] satisfies c.ChangeState[];

export const secondaryRequests = [
  {
    "address": "2.0.0.53/24",
    "interface": "en7",
    "target": "2.0.0.5"
  },
  {
    "address": "2.0.0.53/24",
    "interface": "en7",
    "target": null
  }
] satisfies c.SecondaryRequest[];

export const secondaryPlans = [
  {
    "token": "00c0ffee00c0ffee",
    "expiresInSeconds": 60,
    "kind": "ADD",
    "adapter": {
      "interface": "en7",
      "fingerprint": "ethernet/02:00:00:00:00:01",
      "serviceId": "8D6C"
    },
    "serviceName": "USB LAN",
    "before": {
      "settings": {
        "method": "DHCP",
        "clientId": null
      },
      "addresses": [
        {
          "address": "192.168.1.77",
          "prefix": 24
        }
      ],
      "gateway": "192.168.1.1",
      "defaultRoute": false,
      "dhcpLease": true
    },
    "service": {
      "name": "OLKIV TRACE 2.0.0.53",
      "address": "2.0.0.53/24"
    },
    "route": "2.0.0.0/24",
    "defaultInterface": "en0",
    "nameServers": [
      "172.16.0.1"
    ],
    "warnings": [
      {
        "code": "PUBLIC_ADDRESS"
      },
      {
        "code": "SAVED_SUBNET_OVERLAP",
        "service": "Dock LAN"
      },
      {
        "code": "REMOTE_SESSION_UNKNOWN"
      }
    ]
  },
  {
    "token": "00c0ffee00c0ffee",
    "expiresInSeconds": 60,
    "kind": "REMOVE",
    "adapter": {
      "interface": "en7",
      "fingerprint": "ethernet/02:00:00:00:00:01",
      "serviceId": "8D6C"
    },
    "serviceName": "USB LAN",
    "before": {
      "settings": {
        "method": "DHCP",
        "clientId": null
      },
      "addresses": [
        {
          "address": "192.168.1.77",
          "prefix": 24
        },
        {
          "address": "2.0.0.53",
          "prefix": 24
        }
      ],
      "gateway": "192.168.1.1",
      "defaultRoute": false,
      "dhcpLease": true
    },
    "service": {
      "name": "OLKIV TRACE 2.0.0.53",
      "address": "2.0.0.53/24"
    },
    "route": "2.0.0.0/24",
    "defaultInterface": "en0",
    "nameServers": [
      "172.16.0.1"
    ],
    "warnings": [
      {
        "code": "REMOTE_SESSION_UNKNOWN"
      }
    ]
  },
  {
    "token": "00c0ffee00c0ffee",
    "expiresInSeconds": 60,
    "kind": "ADD",
    "adapter": {
      "interface": "en7",
      "fingerprint": "ethernet/02:00:00:00:00:01",
      "serviceId": "8D6C"
    },
    "serviceName": "USB LAN",
    "before": {
      "settings": {
        "method": "DHCP",
        "clientId": null
      },
      "addresses": [
        {
          "address": "192.168.1.77",
          "prefix": 24
        }
      ],
      "gateway": "192.168.1.1",
      "defaultRoute": false,
      "dhcpLease": true
    },
    "service": {
      "name": "OLKIV TRACE 2.0.0.53",
      "address": "2.0.0.53/24"
    },
    "route": "2.0.0.0/24",
    "defaultInterface": null,
    "nameServers": null,
    "warnings": []
  }
] satisfies c.SecondaryPlan[];

export const secondaryErrors = [
  {
    "code": "WRITE_LOCKED"
  },
  {
    "code": "ADDRESS_IN_USE",
    "interface": "en0"
  },
  {
    "code": "INVALID_TARGET"
  },
  {
    "code": "TARGET_OUTSIDE"
  },
  {
    "code": "ALREADY_ADDED"
  },
  {
    "code": "NOTHING_ADDED"
  },
  {
    "code": "NOT_OWNED",
    "ownership": "CHANGED"
  },
  {
    "code": "STILL_OWNED"
  },
  {
    "code": "RELAY_RUNNING"
  },
  {
    "code": "NOT_CREATED",
    "osError": 1001
  },
  {
    "code": "STALE_PLAN"
  }
] satisfies c.SecondaryCommandError[];

export const secondaryReports = [
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "ADDED",
    "observed": {
      "settings": {
        "method": "DHCP",
        "clientId": null
      },
      "addresses": [
        {
          "address": "192.168.1.77",
          "prefix": 24
        },
        {
          "address": "2.0.0.53",
          "prefix": 24
        }
      ],
      "gateway": "192.168.1.1",
      "defaultRoute": false,
      "dhcpLease": true
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "NOT_ADDED",
    "cause": {
      "code": "WRITE_FAILED",
      "osError": 1001
    },
    "observed": {
      "settings": {
        "method": "DHCP",
        "clientId": null
      },
      "addresses": [
        {
          "address": "192.168.1.77",
          "prefix": 24
        }
      ],
      "gateway": "192.168.1.1",
      "defaultRoute": false,
      "dhcpLease": true
    },
    "recordError": {
      "code": "STORAGE_FULL"
    }
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "ADD_FAILED",
    "cause": {
      "code": "ORIGINAL_AFFECTED"
    },
    "removal": {
      "status": "VERIFIED"
    },
    "observed": {
      "settings": {
        "method": "DHCP",
        "clientId": null
      },
      "addresses": [
        {
          "address": "192.168.1.77",
          "prefix": 24
        }
      ],
      "gateway": "192.168.1.1",
      "defaultRoute": false,
      "dhcpLease": true
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "ADD_FAILED",
    "cause": {
      "code": "ORIGINAL_AFFECTED"
    },
    "removal": {
      "status": "FAILED",
      "cause": {
        "code": "WRITE_FAILED",
        "osError": 1001
      }
    },
    "observed": {
      "settings": {
        "method": "DHCP",
        "clientId": null
      },
      "addresses": [
        {
          "address": "192.168.1.77",
          "prefix": 24
        }
      ],
      "gateway": "192.168.1.1",
      "defaultRoute": false,
      "dhcpLease": true
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "ADD_FAILED",
    "cause": {
      "code": "ORIGINAL_AFFECTED"
    },
    "removal": {
      "status": "UNKNOWN",
      "cause": {
        "code": "ADAPTER_LOST"
      }
    },
    "observed": {
      "settings": {
        "method": "DHCP",
        "clientId": null
      },
      "addresses": [
        {
          "address": "192.168.1.77",
          "prefix": 24
        }
      ],
      "gateway": "192.168.1.1",
      "defaultRoute": false,
      "dhcpLease": true
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "REMOVAL",
    "result": {
      "status": "VERIFIED"
    },
    "observed": {
      "settings": {
        "method": "DHCP",
        "clientId": null
      },
      "addresses": [
        {
          "address": "192.168.1.77",
          "prefix": 24
        }
      ],
      "gateway": "192.168.1.1",
      "defaultRoute": false,
      "dhcpLease": true
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "REMOVAL",
    "result": {
      "status": "FAILED",
      "cause": {
        "code": "WRITE_FAILED",
        "osError": 1001
      }
    },
    "observed": {
      "settings": {
        "method": "DHCP",
        "clientId": null
      },
      "addresses": [
        {
          "address": "192.168.1.77",
          "prefix": 24
        }
      ],
      "gateway": "192.168.1.1",
      "defaultRoute": false,
      "dhcpLease": true
    },
    "recordError": null
  },
  {
    "transactionId": "00c0ffee00c0ffee",
    "outcome": "REMOVAL",
    "result": {
      "status": "UNKNOWN",
      "cause": {
        "code": "ADAPTER_LOST"
      }
    },
    "observed": {
      "settings": {
        "method": "DHCP",
        "clientId": null
      },
      "addresses": [
        {
          "address": "192.168.1.77",
          "prefix": 24
        }
      ],
      "gateway": "192.168.1.1",
      "defaultRoute": false,
      "dhcpLease": true
    },
    "recordError": null
  }
] satisfies c.SecondaryReport[];

export const secondaryStates = [
  {
    "record": null,
    "ownership": null,
    "damagedRecord": null,
    "writeVerified": false
  },
  {
    "record": null,
    "ownership": null,
    "damagedRecord": "/secondary-address.damaged-1.json",
    "writeVerified": true
  },
  {
    "record": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "ADDED",
      "owned": {
        "adapter": {
          "interface": "en7",
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "serviceId": "8D6C"
        },
        "serviceId": "9E7D",
        "service": {
          "name": "OLKIV TRACE 2.0.0.53",
          "address": "2.0.0.53/24"
        }
      },
      "serviceName": "USB LAN",
      "before": {
        "settings": {
          "method": "DHCP",
          "clientId": null
        },
        "addresses": [
          {
            "address": "192.168.1.77",
            "prefix": 24
          }
        ],
        "gateway": "192.168.1.1",
        "defaultRoute": false,
        "dhcpLease": true
      }
    },
    "ownership": "IN_USE",
    "damagedRecord": null,
    "writeVerified": true
  },
  {
    "record": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "ADDED",
      "owned": {
        "adapter": {
          "interface": "en7",
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "serviceId": "8D6C"
        },
        "serviceId": "9E7D",
        "service": {
          "name": "OLKIV TRACE 2.0.0.53",
          "address": "2.0.0.53/24"
        }
      },
      "serviceName": "USB LAN",
      "before": {
        "settings": {
          "method": "DHCP",
          "clientId": null
        },
        "addresses": [
          {
            "address": "192.168.1.77",
            "prefix": 24
          }
        ],
        "gateway": "192.168.1.1",
        "defaultRoute": false,
        "dhcpLease": true
      }
    },
    "ownership": "NOT_IN_USE",
    "damagedRecord": null,
    "writeVerified": true
  },
  {
    "record": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "ADDED",
      "owned": {
        "adapter": {
          "interface": "en7",
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "serviceId": "8D6C"
        },
        "serviceId": "9E7D",
        "service": {
          "name": "OLKIV TRACE 2.0.0.53",
          "address": "2.0.0.53/24"
        }
      },
      "serviceName": "USB LAN",
      "before": {
        "settings": {
          "method": "DHCP",
          "clientId": null
        },
        "addresses": [
          {
            "address": "192.168.1.77",
            "prefix": 24
          }
        ],
        "gateway": "192.168.1.1",
        "defaultRoute": false,
        "dhcpLease": true
      }
    },
    "ownership": "NOT_FOUND",
    "damagedRecord": null,
    "writeVerified": true
  },
  {
    "record": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "ADDED",
      "owned": {
        "adapter": {
          "interface": "en7",
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "serviceId": "8D6C"
        },
        "serviceId": "9E7D",
        "service": {
          "name": "OLKIV TRACE 2.0.0.53",
          "address": "2.0.0.53/24"
        }
      },
      "serviceName": "USB LAN",
      "before": {
        "settings": {
          "method": "DHCP",
          "clientId": null
        },
        "addresses": [
          {
            "address": "192.168.1.77",
            "prefix": 24
          }
        ],
        "gateway": "192.168.1.1",
        "defaultRoute": false,
        "dhcpLease": true
      }
    },
    "ownership": "CHANGED",
    "damagedRecord": null,
    "writeVerified": true
  },
  {
    "record": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "ADDED",
      "owned": {
        "adapter": {
          "interface": "en7",
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "serviceId": "8D6C"
        },
        "serviceId": "9E7D",
        "service": {
          "name": "OLKIV TRACE 2.0.0.53",
          "address": "2.0.0.53/24"
        }
      },
      "serviceName": "USB LAN",
      "before": {
        "settings": {
          "method": "DHCP",
          "clientId": null
        },
        "addresses": [
          {
            "address": "192.168.1.77",
            "prefix": 24
          }
        ],
        "gateway": "192.168.1.1",
        "defaultRoute": false,
        "dhcpLease": true
      }
    },
    "ownership": "ADAPTER_MISSING",
    "damagedRecord": null,
    "writeVerified": true
  },
  {
    "record": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "ADDED",
      "owned": {
        "adapter": {
          "interface": "en7",
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "serviceId": "8D6C"
        },
        "serviceId": "9E7D",
        "service": {
          "name": "OLKIV TRACE 2.0.0.53",
          "address": "2.0.0.53/24"
        }
      },
      "serviceName": "USB LAN",
      "before": {
        "settings": {
          "method": "DHCP",
          "clientId": null
        },
        "addresses": [
          {
            "address": "192.168.1.77",
            "prefix": 24
          }
        ],
        "gateway": "192.168.1.1",
        "defaultRoute": false,
        "dhcpLease": true
      }
    },
    "ownership": "ADAPTER_CHANGED",
    "damagedRecord": null,
    "writeVerified": true
  },
  {
    "record": {
      "transactionId": "00c0ffee00c0ffee",
      "unixMillis": 1797348170342,
      "state": "PENDING",
      "owned": {
        "adapter": {
          "interface": "en7",
          "fingerprint": "ethernet/02:00:00:00:00:01",
          "serviceId": "8D6C"
        },
        "serviceId": "9E7D",
        "service": {
          "name": "OLKIV TRACE 2.0.0.53",
          "address": "2.0.0.53/24"
        }
      },
      "serviceName": "USB LAN",
      "before": {
        "settings": {
          "method": "DHCP",
          "clientId": null
        },
        "addresses": [
          {
            "address": "192.168.1.77",
            "prefix": 24
          }
        ],
        "gateway": "192.168.1.1",
        "defaultRoute": false,
        "dhcpLease": true
      }
    },
    "ownership": "UNKNOWN",
    "damagedRecord": null,
    "writeVerified": true
  }
] satisfies c.SecondaryOverview[];

export const diagnoses = {
  "applicationReacts": {
    "diagnosis": {
      "focus": null,
      "stages": [
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "code": "LINK_UP",
              "name": "en7",
              "speedBps": 1000000000
            }
          ],
          "next": [],
          "stage": "LINK",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "address": "2.0.0.20",
              "code": "REPLIED",
              "rttMs": 0.41,
              "unixMicros": 1797348170342920
            }
          ],
          "next": [],
          "stage": "REACHABILITY",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "ageMs": 0.0,
              "code": "UDP_RECEIVED",
              "packets": 1
            }
          ],
          "next": [],
          "stage": "UDP",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "ageMs": 8.0,
              "code": "VALID_D1",
              "packets": 1,
              "streams": 1
            }
          ],
          "next": [],
          "stage": "D1",
          "status": "CONFIRMED"
        },
        {
          "certainty": "INFERRED",
          "evidence": [
            {
              "code": "ARRIVED_AT_RECEIVER"
            },
            {
              "code": "POINT_AT_RECEIVER"
            }
          ],
          "next": [],
          "stage": "RECEIVER_HOST",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OPERATOR",
          "evidence": [
            {
              "code": "OPERATOR_CONFIRMED",
              "unixMillis": 1797348170342
            }
          ],
          "next": [],
          "stage": "APPLICATION",
          "status": "CONFIRMED"
        }
      ]
    },
    "observations": {
      "adapter": {
        "ipv4": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "link": "UP",
        "name": "en7",
        "speedBps": 1000000000,
        "state": "PRESENT"
      },
      "application": {
        "reacts": true,
        "unixMillis": 1797348170342
      },
      "capture": {
        "checksumErrors": 0,
        "lastPacket": {
          "ageMs": 0,
          "kind": "D1"
        },
        "lastValidAgeMs": 8,
        "listenedMs": 10000,
        "provider": "DIRECT_UDP",
        "receivedPackets": 1,
        "relay": null,
        "state": "RUNNING",
        "streamDestinations": [
          "2.0.0.10"
        ],
        "validPackets": 1
      },
      "capturePoint": "RECEIVER_HOST",
      "probe": {
        "ageMs": 0,
        "outcome": {
          "code": "REPLIED",
          "rttMs": 0.41
        },
        "unixMicros": 1797348170342920
      },
      "target": "2.0.0.20"
    }
  },
  "applicationSilent": {
    "diagnosis": {
      "focus": "APPLICATION",
      "stages": [
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "code": "LINK_UP",
              "name": "en7",
              "speedBps": 1000000000
            }
          ],
          "next": [],
          "stage": "LINK",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "address": "2.0.0.20",
              "code": "REPLIED",
              "rttMs": 0.41,
              "unixMicros": 1797348170342920
            }
          ],
          "next": [],
          "stage": "REACHABILITY",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "ageMs": 0.0,
              "code": "UDP_RECEIVED",
              "packets": 1
            }
          ],
          "next": [],
          "stage": "UDP",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "ageMs": 8.0,
              "code": "VALID_D1",
              "packets": 1,
              "streams": 1
            }
          ],
          "next": [],
          "stage": "D1",
          "status": "CONFIRMED"
        },
        {
          "certainty": "INFERRED",
          "evidence": [
            {
              "code": "ARRIVED_AT_RECEIVER"
            },
            {
              "code": "POINT_AT_RECEIVER"
            }
          ],
          "next": [],
          "stage": "RECEIVER_HOST",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OPERATOR",
          "evidence": [
            {
              "code": "OPERATOR_DENIED",
              "unixMillis": 1797348170342
            }
          ],
          "next": [
            "CHECK_APPLICATION_PORT",
            "CHECK_APPLICATION_CAMERA",
            "CHECK_FIREWALL",
            "CHECK_APPLICATION_COORDINATES"
          ],
          "stage": "APPLICATION",
          "status": "FAILED"
        }
      ]
    },
    "observations": {
      "adapter": {
        "ipv4": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "link": "UP",
        "name": "en7",
        "speedBps": 1000000000,
        "state": "PRESENT"
      },
      "application": {
        "reacts": false,
        "unixMillis": 1797348170342
      },
      "capture": {
        "checksumErrors": 0,
        "lastPacket": {
          "ageMs": 0,
          "kind": "D1"
        },
        "lastValidAgeMs": 8,
        "listenedMs": 10000,
        "provider": "DIRECT_UDP",
        "receivedPackets": 1,
        "relay": null,
        "state": "RUNNING",
        "streamDestinations": [
          "2.0.0.10"
        ],
        "validPackets": 1
      },
      "capturePoint": "RECEIVER_HOST",
      "probe": {
        "ageMs": 0,
        "outcome": {
          "code": "REPLIED",
          "rttMs": 0.41
        },
        "unixMicros": 1797348170342920
      },
      "target": "2.0.0.20"
    }
  },
  "atReceiver": {
    "diagnosis": {
      "focus": "APPLICATION",
      "stages": [
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "code": "LINK_UP",
              "name": "en7",
              "speedBps": 1000000000
            }
          ],
          "next": [],
          "stage": "LINK",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "address": "2.0.0.20",
              "code": "REPLIED",
              "rttMs": 0.41,
              "unixMicros": 1797348170342920
            }
          ],
          "next": [],
          "stage": "REACHABILITY",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "ageMs": 0.0,
              "code": "UDP_RECEIVED",
              "packets": 1
            }
          ],
          "next": [],
          "stage": "UDP",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "ageMs": 8.0,
              "code": "VALID_D1",
              "packets": 1,
              "streams": 1
            }
          ],
          "next": [],
          "stage": "D1",
          "status": "CONFIRMED"
        },
        {
          "certainty": "INFERRED",
          "evidence": [
            {
              "code": "ARRIVED_AT_RECEIVER"
            },
            {
              "code": "POINT_AT_RECEIVER"
            }
          ],
          "next": [],
          "stage": "RECEIVER_HOST",
          "status": "CONFIRMED"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "OPERATOR_NOT_ASKED"
            },
            {
              "code": "HOST_IS_NOT_APPLICATION"
            }
          ],
          "next": [
            "ASK_OPERATOR"
          ],
          "stage": "APPLICATION",
          "status": "UNKNOWN"
        }
      ]
    },
    "observations": {
      "adapter": {
        "ipv4": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "link": "UP",
        "name": "en7",
        "speedBps": 1000000000,
        "state": "PRESENT"
      },
      "application": null,
      "capture": {
        "checksumErrors": 0,
        "lastPacket": {
          "ageMs": 0,
          "kind": "D1"
        },
        "lastValidAgeMs": 8,
        "listenedMs": 10000,
        "provider": "DIRECT_UDP",
        "receivedPackets": 1,
        "relay": null,
        "state": "RUNNING",
        "streamDestinations": [
          "2.0.0.10"
        ],
        "validPackets": 1
      },
      "capturePoint": "RECEIVER_HOST",
      "probe": {
        "ageMs": 0,
        "outcome": {
          "code": "REPLIED",
          "rttMs": 0.41
        },
        "unixMicros": 1797348170342920
      },
      "target": "2.0.0.20"
    }
  },
  "malformed": {
    "diagnosis": {
      "focus": "D1",
      "stages": [
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "code": "LINK_UP",
              "name": "en7",
              "speedBps": 1000000000
            }
          ],
          "next": [],
          "stage": "LINK",
          "status": "CONFIRMED"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "NO_TARGET"
            }
          ],
          "next": [
            "ENTER_TARGET"
          ],
          "stage": "REACHABILITY",
          "status": "UNKNOWN"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "ageMs": 0.0,
              "code": "UDP_RECEIVED",
              "packets": 2
            }
          ],
          "next": [],
          "stage": "UDP",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "code": "NO_VALID_D1",
              "packets": 2
            },
            {
              "code": "MALFORMED_D1"
            },
            {
              "code": "CHECKSUM_ERRORS",
              "count": 1
            }
          ],
          "next": [
            "INSPECT_PACKET",
            "CHECK_SENDER_FORMAT"
          ],
          "stage": "D1",
          "status": "FAILED"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "POINT_NOT_STATED"
            }
          ],
          "next": [
            "STATE_POINT",
            "CAPTURE_AT_RECEIVER"
          ],
          "stage": "RECEIVER_HOST",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "OPERATOR_NOT_ASKED"
            }
          ],
          "next": [
            "ASK_OPERATOR"
          ],
          "stage": "APPLICATION",
          "status": "UNKNOWN"
        }
      ]
    },
    "observations": {
      "adapter": {
        "ipv4": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "link": "UP",
        "name": "en7",
        "speedBps": 1000000000,
        "state": "PRESENT"
      },
      "application": null,
      "capture": {
        "checksumErrors": 1,
        "lastPacket": {
          "ageMs": 0,
          "kind": "INVALID_D1"
        },
        "lastValidAgeMs": null,
        "listenedMs": 10000,
        "provider": "DIRECT_UDP",
        "receivedPackets": 2,
        "relay": null,
        "state": "RUNNING",
        "streamDestinations": [],
        "validPackets": 0
      },
      "capturePoint": null,
      "probe": null,
      "target": null
    }
  },
  "noPermission": {
    "diagnosis": {
      "focus": "REACHABILITY",
      "stages": [
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "code": "LINK_UP",
              "name": "en7",
              "speedBps": 1000000000
            }
          ],
          "next": [],
          "stage": "LINK",
          "status": "CONFIRMED"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "NO_TARGET"
            }
          ],
          "next": [
            "ENTER_TARGET"
          ],
          "stage": "REACHABILITY",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "PERMISSION_DENIED"
            }
          ],
          "next": [
            "GRANT_CAPTURE_ACCESS",
            "USE_DIRECT_UDP"
          ],
          "stage": "UDP",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "UDP_NOT_CURRENT"
            }
          ],
          "next": [
            "SETTLE_EARLIER_STAGE"
          ],
          "stage": "D1",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "POINT_NOT_STATED"
            }
          ],
          "next": [
            "STATE_POINT",
            "CAPTURE_AT_RECEIVER"
          ],
          "stage": "RECEIVER_HOST",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "OPERATOR_NOT_ASKED"
            }
          ],
          "next": [
            "ASK_OPERATOR"
          ],
          "stage": "APPLICATION",
          "status": "UNKNOWN"
        }
      ]
    },
    "observations": {
      "adapter": {
        "ipv4": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "link": "UP",
        "name": "en7",
        "speedBps": 1000000000,
        "state": "PRESENT"
      },
      "application": null,
      "capture": {
        "checksumErrors": 0,
        "lastPacket": null,
        "lastValidAgeMs": null,
        "listenedMs": 0,
        "provider": "PCAP",
        "receivedPackets": 0,
        "relay": null,
        "state": "PERMISSION_DENIED",
        "streamDestinations": [],
        "validPackets": 0
      },
      "capturePoint": null,
      "probe": null,
      "target": null
    }
  },
  "nothing": {
    "diagnosis": {
      "focus": "LINK",
      "stages": [
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "NO_ADAPTER_CHOSEN"
            }
          ],
          "next": [
            "CHOOSE_ADAPTER"
          ],
          "stage": "LINK",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "NO_TARGET"
            }
          ],
          "next": [
            "ENTER_TARGET"
          ],
          "stage": "REACHABILITY",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "NO_CAPTURE"
            }
          ],
          "next": [
            "START_CAPTURE"
          ],
          "stage": "UDP",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "UDP_NOT_CURRENT"
            }
          ],
          "next": [
            "SETTLE_EARLIER_STAGE"
          ],
          "stage": "D1",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "POINT_NOT_STATED"
            }
          ],
          "next": [
            "STATE_POINT",
            "CAPTURE_AT_RECEIVER"
          ],
          "stage": "RECEIVER_HOST",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "OPERATOR_NOT_ASKED"
            }
          ],
          "next": [
            "ASK_OPERATOR"
          ],
          "stage": "APPLICATION",
          "status": "UNKNOWN"
        }
      ]
    },
    "observations": {
      "adapter": null,
      "application": null,
      "capture": null,
      "capturePoint": null,
      "probe": null,
      "target": null
    }
  },
  "receiving": {
    "diagnosis": {
      "focus": "RECEIVER_HOST",
      "stages": [
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "code": "LINK_UP",
              "name": "en7",
              "speedBps": 1000000000
            }
          ],
          "next": [],
          "stage": "LINK",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "address": "2.0.0.20",
              "code": "REPLIED",
              "rttMs": 0.41,
              "unixMicros": 1797348170342920
            }
          ],
          "next": [],
          "stage": "REACHABILITY",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "ageMs": 0.0,
              "code": "UDP_RECEIVED",
              "packets": 1
            }
          ],
          "next": [],
          "stage": "UDP",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "ageMs": 8.0,
              "code": "VALID_D1",
              "packets": 1,
              "streams": 1
            }
          ],
          "next": [],
          "stage": "D1",
          "status": "CONFIRMED"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "POINT_NOT_STATED"
            }
          ],
          "next": [
            "STATE_POINT",
            "CAPTURE_AT_RECEIVER"
          ],
          "stage": "RECEIVER_HOST",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "OPERATOR_NOT_ASKED"
            }
          ],
          "next": [
            "ASK_OPERATOR"
          ],
          "stage": "APPLICATION",
          "status": "UNKNOWN"
        }
      ]
    },
    "observations": {
      "adapter": {
        "ipv4": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "link": "UP",
        "name": "en7",
        "speedBps": 1000000000,
        "state": "PRESENT"
      },
      "application": null,
      "capture": {
        "checksumErrors": 0,
        "lastPacket": {
          "ageMs": 0,
          "kind": "D1"
        },
        "lastValidAgeMs": 8,
        "listenedMs": 10000,
        "provider": "DIRECT_UDP",
        "receivedPackets": 1,
        "relay": null,
        "state": "RUNNING",
        "streamDestinations": [
          "2.0.0.10"
        ],
        "validPackets": 1
      },
      "capturePoint": null,
      "probe": {
        "ageMs": 0,
        "outcome": {
          "code": "REPLIED",
          "rttMs": 0.41
        },
        "unixMicros": 1797348170342920
      },
      "target": "2.0.0.20"
    }
  },
  "relayed": {
    "diagnosis": {
      "focus": "RECEIVER_HOST",
      "stages": [
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "code": "LINK_UP",
              "name": "en7",
              "speedBps": 1000000000
            }
          ],
          "next": [],
          "stage": "LINK",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "address": "2.0.0.20",
              "code": "REPLIED",
              "rttMs": 0.41,
              "unixMicros": 1797348170342920
            }
          ],
          "next": [],
          "stage": "REACHABILITY",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "ageMs": 0.0,
              "code": "UDP_RECEIVED",
              "packets": 1
            }
          ],
          "next": [],
          "stage": "UDP",
          "status": "CONFIRMED"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "ageMs": 8.0,
              "code": "VALID_D1",
              "packets": 1,
              "streams": 1
            }
          ],
          "next": [],
          "stage": "D1",
          "status": "CONFIRMED"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "RELAYED_ON",
              "destination": "192.0.2.40:20000",
              "sent": 1
            }
          ],
          "next": [
            "CAPTURE_AT_RECEIVER"
          ],
          "stage": "RECEIVER_HOST",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "OPERATOR_NOT_ASKED"
            }
          ],
          "next": [
            "ASK_OPERATOR"
          ],
          "stage": "APPLICATION",
          "status": "UNKNOWN"
        }
      ]
    },
    "observations": {
      "adapter": {
        "ipv4": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "link": "UP",
        "name": "en7",
        "speedBps": 1000000000,
        "state": "PRESENT"
      },
      "application": null,
      "capture": {
        "checksumErrors": 0,
        "lastPacket": {
          "ageMs": 0,
          "kind": "D1"
        },
        "lastValidAgeMs": 8,
        "listenedMs": 10000,
        "provider": "DIRECT_UDP",
        "receivedPackets": 1,
        "relay": {
          "destination": "192.0.2.40:20000",
          "running": true,
          "sent": 1
        },
        "state": "RUNNING",
        "streamDestinations": [
          "2.0.0.10"
        ],
        "validPackets": 1
      },
      "capturePoint": "RECEIVER_HOST",
      "probe": {
        "ageMs": 0,
        "outcome": {
          "code": "REPLIED",
          "rttMs": 0.41
        },
        "unixMicros": 1797348170342920
      },
      "target": "2.0.0.20"
    }
  },
  "silentSwitchPort": {
    "diagnosis": {
      "focus": "UDP",
      "stages": [
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "code": "LINK_UP",
              "name": "en7",
              "speedBps": 1000000000
            }
          ],
          "next": [],
          "stage": "LINK",
          "status": "CONFIRMED"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "address": "2.0.0.20",
              "code": "NO_REPLY",
              "unixMicros": 1797348170342920
            }
          ],
          "next": [
            "LOOK_FOR_OTHER_EVIDENCE",
            "CHECK_IP_SETTINGS"
          ],
          "stage": "REACHABILITY",
          "status": "UNKNOWN"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "code": "UDP_NONE",
              "listenedMs": 12000.0
            }
          ],
          "next": [
            "USE_MIRROR_OR_TAP",
            "CHECK_SENDER_OUTPUT",
            "CHECK_PORT_FILTER"
          ],
          "stage": "UDP",
          "status": "FAILED"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "UDP_NOT_CURRENT"
            }
          ],
          "next": [
            "SETTLE_EARLIER_STAGE"
          ],
          "stage": "D1",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "POINT_ELSEWHERE",
              "point": "SWITCH_PORT"
            }
          ],
          "next": [
            "CAPTURE_AT_RECEIVER"
          ],
          "stage": "RECEIVER_HOST",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "OPERATOR_NOT_ASKED"
            }
          ],
          "next": [
            "ASK_OPERATOR"
          ],
          "stage": "APPLICATION",
          "status": "UNKNOWN"
        }
      ]
    },
    "observations": {
      "adapter": {
        "ipv4": [
          {
            "address": "2.0.0.10",
            "prefix": 24
          }
        ],
        "link": "UP",
        "name": "en7",
        "speedBps": 1000000000,
        "state": "PRESENT"
      },
      "application": null,
      "capture": {
        "checksumErrors": 0,
        "lastPacket": null,
        "lastValidAgeMs": null,
        "listenedMs": 12000,
        "provider": "PCAP",
        "receivedPackets": 0,
        "relay": null,
        "state": "RUNNING",
        "streamDestinations": [],
        "validPackets": 0
      },
      "capturePoint": "SWITCH_PORT",
      "probe": {
        "ageMs": 0,
        "outcome": {
          "code": "NO_REPLY"
        },
        "unixMicros": 1797348170342920
      },
      "target": "2.0.0.20"
    }
  },
  "unplugged": {
    "diagnosis": {
      "focus": "LINK",
      "stages": [
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "code": "ADAPTER_ABSENT",
              "name": "en7"
            }
          ],
          "next": [
            "CONNECT_ADAPTER"
          ],
          "stage": "LINK",
          "status": "FAILED"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "ANSWER_BEFORE_LINK_LOSS"
            },
            {
              "address": "2.0.0.20",
              "code": "REPLIED",
              "rttMs": 0.41,
              "unixMicros": 1797348170342920
            }
          ],
          "next": [
            "PING_TARGET"
          ],
          "stage": "REACHABILITY",
          "status": "UNKNOWN"
        },
        {
          "certainty": "OBSERVED",
          "evidence": [
            {
              "code": "UDP_NONE",
              "listenedMs": 10000.0
            }
          ],
          "next": [
            "CHECK_SENDER_OUTPUT",
            "SEND_TO_THIS_MAC",
            "CHECK_FIREWALL"
          ],
          "stage": "UDP",
          "status": "FAILED"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "UDP_NOT_CURRENT"
            }
          ],
          "next": [
            "SETTLE_EARLIER_STAGE"
          ],
          "stage": "D1",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "POINT_NOT_STATED"
            }
          ],
          "next": [
            "STATE_POINT",
            "CAPTURE_AT_RECEIVER"
          ],
          "stage": "RECEIVER_HOST",
          "status": "UNKNOWN"
        },
        {
          "certainty": "NOT_OBSERVED",
          "evidence": [
            {
              "code": "OPERATOR_NOT_ASKED"
            }
          ],
          "next": [
            "ASK_OPERATOR"
          ],
          "stage": "APPLICATION",
          "status": "UNKNOWN"
        }
      ]
    },
    "observations": {
      "adapter": {
        "name": "en7",
        "state": "ABSENT"
      },
      "application": null,
      "capture": {
        "checksumErrors": 0,
        "lastPacket": null,
        "lastValidAgeMs": null,
        "listenedMs": 10000,
        "provider": "DIRECT_UDP",
        "receivedPackets": 0,
        "relay": null,
        "state": "RUNNING",
        "streamDestinations": [],
        "validPackets": 0
      },
      "capturePoint": null,
      "probe": {
        "ageMs": 0,
        "outcome": {
          "code": "REPLIED",
          "rttMs": 0.41
        },
        "unixMicros": 1797348170342920
      },
      "target": "2.0.0.20"
    }
  }
} satisfies Record<string, c.DiagnosisCase>;

export const savedDiagnosis = {
  "file": "diagnosis-20261226-101500.json",
  "schemaVersion": 2,
  "appVersion": "0.2.0",
  "timeUtc": "2026-12-26T01:15:00.000000Z",
  "unixMicros": 1798247700000000,
  "observations": {
    "adapter": {
      "state": "PRESENT",
      "name": "en7",
      "link": "UP",
      "speedBps": 1000000000,
      "ipv4": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ]
    },
    "target": null,
    "probe": null,
    "capture": {
      "provider": "PCAP",
      "state": "PERMISSION_DENIED",
      "listenedMs": 0.0,
      "receivedPackets": 0,
      "lastPacket": null,
      "validPackets": 0,
      "checksumErrors": 0,
      "lastValidAgeMs": null,
      "streamDestinations": [],
      "relay": null
    },
    "capturePoint": null,
    "application": null
  },
  "diagnosis": {
    "stages": [
      {
        "stage": "LINK",
        "status": "CONFIRMED",
        "certainty": "OBSERVED",
        "evidence": [
          {
            "code": "LINK_UP",
            "name": "en7",
            "speedBps": 1000000000
          }
        ],
        "next": []
      },
      {
        "stage": "REACHABILITY",
        "status": "UNKNOWN",
        "certainty": "NOT_OBSERVED",
        "evidence": [
          {
            "code": "NO_TARGET"
          }
        ],
        "next": [
          "ENTER_TARGET"
        ]
      },
      {
        "stage": "UDP",
        "status": "UNKNOWN",
        "certainty": "NOT_OBSERVED",
        "evidence": [
          {
            "code": "PERMISSION_DENIED"
          }
        ],
        "next": [
          "GRANT_CAPTURE_ACCESS",
          "USE_DIRECT_UDP"
        ]
      },
      {
        "stage": "D1",
        "status": "UNKNOWN",
        "certainty": "NOT_OBSERVED",
        "evidence": [
          {
            "code": "UDP_NOT_CURRENT"
          }
        ],
        "next": [
          "SETTLE_EARLIER_STAGE"
        ]
      },
      {
        "stage": "RECEIVER_HOST",
        "status": "UNKNOWN",
        "certainty": "NOT_OBSERVED",
        "evidence": [
          {
            "code": "POINT_NOT_STATED"
          }
        ],
        "next": [
          "STATE_POINT",
          "CAPTURE_AT_RECEIVER"
        ]
      },
      {
        "stage": "APPLICATION",
        "status": "UNKNOWN",
        "certainty": "NOT_OBSERVED",
        "evidence": [
          {
            "code": "OPERATOR_NOT_ASKED"
          }
        ],
        "next": [
          "ASK_OPERATOR"
        ]
      }
    ],
    "focus": "REACHABILITY"
  },
  "events": {
    "entries": [
      {
        "unixMillis": 1798247700000,
        "event": {
          "code": "CAPTURE_STARTED",
          "provider": "DIRECT_UDP",
          "interface": "en8"
        }
      },
      {
        "unixMillis": 1798247701000,
        "event": {
          "code": "CAPTURE_STARTED",
          "provider": "PCAP",
          "interface": null
        }
      },
      {
        "unixMillis": 1798247702000,
        "event": {
          "code": "CAPTURE_STOPPED"
        }
      },
      {
        "unixMillis": 1798247703000,
        "event": {
          "code": "UDP_FIRST"
        }
      },
      {
        "unixMillis": 1798247704000,
        "event": {
          "code": "VALID_D1"
        }
      },
      {
        "unixMillis": 1798247705000,
        "event": {
          "code": "UDP_STOPPED"
        }
      },
      {
        "unixMillis": 1798247706000,
        "event": {
          "code": "NO_VALID_D1"
        }
      },
      {
        "unixMillis": 1798247707000,
        "event": {
          "code": "D1_ERRORS",
          "count": 4
        }
      },
      {
        "unixMillis": 1798247708000,
        "event": {
          "code": "ADAPTER_LOST",
          "name": "en8"
        }
      },
      {
        "unixMillis": 1798247709000,
        "event": {
          "code": "ADAPTER_BACK",
          "name": "en8"
        }
      },
      {
        "unixMillis": 1798247710000,
        "event": {
          "code": "CAPTURE_HELD"
        }
      },
      {
        "unixMillis": 1798247711000,
        "event": {
          "code": "CAPTURE_RESUMED"
        }
      },
      {
        "unixMillis": 1798247712000,
        "event": {
          "code": "PERMISSION_DENIED"
        }
      },
      {
        "unixMillis": 1798247713000,
        "event": {
          "code": "CAPTURE_FAILED",
          "error": "INTERFACE_DOWN"
        }
      },
      {
        "unixMillis": 1798247714000,
        "event": {
          "code": "START_REFUSED",
          "error": "BIND_FAILED"
        }
      },
      {
        "unixMillis": 1798247715000,
        "event": {
          "code": "PING_REPLIED",
          "address": "192.0.2.5",
          "rttMs": 0.42
        }
      },
      {
        "unixMillis": 1798247716000,
        "event": {
          "code": "PING_NO_REPLY",
          "address": "192.0.2.5"
        }
      },
      {
        "unixMillis": 1798247717000,
        "event": {
          "code": "PING_SEND_FAILED",
          "address": "192.0.2.5",
          "osError": 65
        }
      },
      {
        "unixMillis": 1798247718000,
        "event": {
          "code": "TCP_PORT",
          "address": "192.0.2.5",
          "port": 2222,
          "outcome": "OPEN"
        }
      },
      {
        "unixMillis": 1798247719000,
        "event": {
          "code": "TCP_PORT",
          "address": "192.0.2.5",
          "port": 22,
          "outcome": "REFUSED"
        }
      },
      {
        "unixMillis": 1798247720000,
        "event": {
          "code": "TCP_PORT",
          "address": "192.0.2.5",
          "port": 23,
          "outcome": "TIMED_OUT"
        }
      },
      {
        "unixMillis": 1798247721000,
        "event": {
          "code": "TCP_PORT",
          "address": "192.0.2.5",
          "port": 24,
          "outcome": "UNREACHABLE"
        }
      },
      {
        "unixMillis": 1798247722000,
        "event": {
          "code": "TCP_PORT",
          "address": "192.0.2.5",
          "port": 25,
          "outcome": "FAILED"
        }
      }
    ],
    "dropped": 3
  }
} satisfies c.SavedDiagnosis;

export const savedDiagnosisVersion1 = {
  "file": "diagnosis-20261226-101500.json",
  "schemaVersion": 1,
  "appVersion": "0.2.0",
  "timeUtc": "2026-12-26T01:15:00.000000Z",
  "unixMicros": 1798247700000000,
  "observations": {
    "adapter": {
      "state": "PRESENT",
      "name": "en7",
      "link": "UP",
      "speedBps": 1000000000,
      "ipv4": [
        {
          "address": "2.0.0.10",
          "prefix": 24
        }
      ]
    },
    "target": null,
    "probe": null,
    "capture": {
      "provider": "PCAP",
      "state": "PERMISSION_DENIED",
      "listenedMs": 0.0,
      "receivedPackets": 0,
      "lastPacket": null,
      "validPackets": 0,
      "checksumErrors": 0,
      "lastValidAgeMs": null,
      "streamDestinations": [],
      "relay": null
    },
    "capturePoint": null,
    "application": null
  },
  "diagnosis": {
    "stages": [
      {
        "stage": "LINK",
        "status": "CONFIRMED",
        "certainty": "OBSERVED",
        "evidence": [
          {
            "code": "LINK_UP",
            "name": "en7",
            "speedBps": 1000000000
          }
        ],
        "next": []
      },
      {
        "stage": "REACHABILITY",
        "status": "UNKNOWN",
        "certainty": "NOT_OBSERVED",
        "evidence": [
          {
            "code": "NO_TARGET"
          }
        ],
        "next": [
          "ENTER_TARGET"
        ]
      },
      {
        "stage": "UDP",
        "status": "UNKNOWN",
        "certainty": "NOT_OBSERVED",
        "evidence": [
          {
            "code": "PERMISSION_DENIED"
          }
        ],
        "next": [
          "GRANT_CAPTURE_ACCESS",
          "USE_DIRECT_UDP"
        ]
      },
      {
        "stage": "D1",
        "status": "UNKNOWN",
        "certainty": "NOT_OBSERVED",
        "evidence": [
          {
            "code": "UDP_NOT_CURRENT"
          }
        ],
        "next": [
          "SETTLE_EARLIER_STAGE"
        ]
      },
      {
        "stage": "RECEIVER_HOST",
        "status": "UNKNOWN",
        "certainty": "NOT_OBSERVED",
        "evidence": [
          {
            "code": "POINT_NOT_STATED"
          }
        ],
        "next": [
          "STATE_POINT",
          "CAPTURE_AT_RECEIVER"
        ]
      },
      {
        "stage": "APPLICATION",
        "status": "UNKNOWN",
        "certainty": "NOT_OBSERVED",
        "evidence": [
          {
            "code": "OPERATOR_NOT_ASKED"
          }
        ],
        "next": [
          "ASK_OPERATOR"
        ]
      }
    ],
    "focus": "REACHABILITY"
  },
  "events": null
} satisfies c.SavedDiagnosis;

export const diagnosisEvidence = [
  {
    "code": "NO_ADAPTER_CHOSEN"
  },
  {
    "code": "ADAPTER_UNREADABLE",
    "name": "en7"
  },
  {
    "code": "ADAPTER_ABSENT",
    "name": "en7"
  },
  {
    "code": "LINK_UP",
    "name": "en7",
    "speedBps": null
  },
  {
    "code": "LINK_DOWN",
    "name": "en7"
  },
  {
    "code": "LINK_UNKNOWN",
    "name": "en7"
  },
  {
    "code": "NO_TARGET"
  },
  {
    "code": "NO_ADDRESS",
    "name": "en7"
  },
  {
    "code": "OFF_SUBNET",
    "address": "2.0.0.20",
    "name": "en7"
  },
  {
    "code": "NOT_PROBED",
    "address": "2.0.0.20"
  },
  {
    "code": "REPLIED",
    "address": "2.0.0.20",
    "rttMs": 0.41,
    "unixMicros": 1797348170342920
  },
  {
    "code": "ARP_ONLY",
    "address": "2.0.0.20",
    "unixMicros": 1797348170342920
  },
  {
    "code": "NO_REPLY",
    "address": "2.0.0.20",
    "unixMicros": 1797348170342920
  },
  {
    "code": "SEND_FAILED",
    "address": "2.0.0.20",
    "osError": null,
    "unixMicros": 1797348170342920
  },
  {
    "code": "ANSWER_OUTDATED"
  },
  {
    "code": "ANSWER_BEFORE_LINK_LOSS"
  },
  {
    "code": "NO_CAPTURE"
  },
  {
    "code": "PERMISSION_DENIED"
  },
  {
    "code": "CAPTURE_FAILED"
  },
  {
    "code": "CAPTURE_HELD"
  },
  {
    "code": "CAPTURE_ENDED"
  },
  {
    "code": "WAITING",
    "listenedMs": 6000.0
  },
  {
    "code": "UDP_RECEIVED",
    "packets": 3600,
    "ageMs": 8.5
  },
  {
    "code": "UDP_NONE",
    "listenedMs": 6000.0
  },
  {
    "code": "UDP_SILENT",
    "packets": 3600,
    "ageMs": 8.5
  },
  {
    "code": "UDP_NOT_CURRENT"
  },
  {
    "code": "VALID_D1",
    "packets": 3600,
    "streams": 1,
    "ageMs": 8.5
  },
  {
    "code": "D1_SILENT",
    "ageMs": 8.5
  },
  {
    "code": "NO_VALID_D1",
    "packets": 3600
  },
  {
    "code": "D1_STOPPED",
    "ageMs": 8.5
  },
  {
    "code": "MALFORMED_D1"
  },
  {
    "code": "NOT_D1"
  },
  {
    "code": "CHECKSUM_ERRORS",
    "count": 4
  },
  {
    "code": "POINT_NOT_STATED"
  },
  {
    "code": "POINT_AT_RECEIVER"
  },
  {
    "code": "ARRIVED_AT_RECEIVER"
  },
  {
    "code": "ADDRESSED_ELSEWHERE"
  },
  {
    "code": "NOTHING_AT_RECEIVER"
  },
  {
    "code": "NO_VALID_D1_AT_RECEIVER"
  },
  {
    "code": "RECEIVER_NOT_SETTLED"
  },
  {
    "code": "RELAYED_ON",
    "destination": "2.0.0.20:20000",
    "sent": 3600
  },
  {
    "code": "OPERATOR_CONFIRMED",
    "unixMillis": 1
  },
  {
    "code": "OPERATOR_DENIED",
    "unixMillis": 1
  },
  {
    "code": "OPERATOR_NOT_ASKED"
  },
  {
    "code": "HOST_IS_NOT_APPLICATION"
  },
  {
    "code": "POINT_ELSEWHERE",
    "point": "SWITCH_PORT"
  },
  {
    "code": "POINT_ELSEWHERE",
    "point": "MIRROR_PORT"
  },
  {
    "code": "POINT_ELSEWHERE",
    "point": "TAP"
  },
  {
    "code": "POINT_ELSEWHERE",
    "point": "SENDER_HOST"
  },
  {
    "code": "POINT_ELSEWHERE",
    "point": "RECEIVER_HOST"
  }
] satisfies c.Evidence[];

export const nextSteps = [
  "SETTLE_EARLIER_STAGE",
  "CHOOSE_ADAPTER",
  "CONNECT_ADAPTER",
  "CHECK_CABLE",
  "ENTER_TARGET",
  "CHECK_IP_SETTINGS",
  "PING_TARGET",
  "LOOK_FOR_OTHER_EVIDENCE",
  "START_CAPTURE",
  "KEEP_WAITING",
  "GRANT_CAPTURE_ACCESS",
  "USE_DIRECT_UDP",
  "CHECK_CAPTURE_ERROR",
  "CHECK_SENDER_OUTPUT",
  "SEND_TO_THIS_MAC",
  "CHECK_FIREWALL",
  "CHECK_PORT_FILTER",
  "USE_MIRROR_OR_TAP",
  "CHECK_PORT",
  "CHECK_SENDER_FORMAT",
  "INSPECT_PACKET",
  "STATE_POINT",
  "CAPTURE_AT_RECEIVER",
  "CHECK_RECEIVER_ADDRESS",
  "CHECK_RELAY",
  "ASK_OPERATOR",
  "CHECK_APPLICATION_PORT",
  "CHECK_APPLICATION_CAMERA",
  "CHECK_APPLICATION_COORDINATES"
] satisfies c.NextStep[];

export const updateSettingsInput = [
  {
    "autoCheck": true,
    "introSeen": false
  },
  {
    "autoCheck": false,
    "introSeen": true
  }
] satisfies c.UpdateSettings[];

export const updateSettings = {
  "autoCheck": true,
  "introSeen": false
} satisfies c.UpdateSettings;

export const updateChecks = [
  {
    "state": "CURRENT",
    "current": "0.4.0"
  },
  {
    "state": "AVAILABLE",
    "current": "0.4.0",
    "version": "0.4.1",
    "notes": "- Fixes",
    "date": "2026-12-27T09:00:00Z"
  },
  {
    "state": "AVAILABLE",
    "current": "0.4.0",
    "version": "0.4.1",
    "notes": null,
    "date": null
  }
] satisfies c.UpdateCheck[];

export const updateProgress = [
  {
    "received": 1024,
    "total": 4096
  },
  {
    "received": 1024,
    "total": null
  }
] satisfies c.UpdateProgress[];

export const updateErrors = [
  {
    "code": "OFFLINE",
    "detail": "detail"
  },
  {
    "code": "SERVER",
    "detail": "detail"
  },
  {
    "code": "BAD_SIGNATURE",
    "detail": "detail"
  },
  {
    "code": "NOTHING_TO_INSTALL"
  },
  {
    "code": "ALREADY_RUNNING"
  },
  {
    "code": "INSTALL_FAILED",
    "detail": "detail"
  },
  {
    "code": "SETTINGS_UNAVAILABLE",
    "detail": "detail"
  },
  {
    "code": "BUSY",
    "activity": "CAPTURE"
  },
  {
    "code": "BUSY",
    "activity": "RELAY"
  },
  {
    "code": "BUSY",
    "activity": "SIGNAL"
  },
  {
    "code": "BUSY",
    "activity": "CHANGE"
  }
] satisfies c.UpdateError[];

export const settingsInfo = [
  {
    "dataFolder": "/Users/test/Library/Application Support/com.olkivlabs.trace",
    "recordingsFolder": "/Users/test/Library/Application Support/com.olkivlabs.trace/recordings",
    "recordingsFolderExists": true,
    "osVersion": "Version 26.5 (Build 25F71)",
    "passiveCapture": "DENIED"
  },
  {
    "dataFolder": "/Users/test/Library/Application Support/com.olkivlabs.trace",
    "recordingsFolder": "/Users/test/Library/Application Support/com.olkivlabs.trace/recordings",
    "recordingsFolderExists": false,
    "osVersion": "Version 26.5 (Build 25F71)",
    "passiveCapture": "GRANTED"
  },
  {
    "dataFolder": "/Users/test/Library/Application Support/com.olkivlabs.trace",
    "recordingsFolder": "/Users/test/Library/Application Support/com.olkivlabs.trace/recordings",
    "recordingsFolderExists": true,
    "osVersion": "Version 26.5 (Build 25F71)",
    "passiveCapture": "UNKNOWN"
  }
] satisfies c.SettingsInfo[];
