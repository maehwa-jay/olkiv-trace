"""OLKIV TRACE NAM reference module. Read-only by default; IPv4 writes opt-in.
Python 3.10+, psutil. No shell, no automatic elevation, no network probing.
Native write backends are candidates pending isolated hardware validation.
"""
from __future__ import annotations
import argparse
import ctypes
import dataclasses
import hashlib
import ipaddress as ip
import json
import os
import platform
import re
import socket
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path
from typing import Any
import psutil

class AdapterError(RuntimeError): pass

def run(args: list[str], timeout: int = 35) -> str:
    env = dict(os.environ)
    if os.name != 'nt': env.update(LC_ALL='C', LANG='C')
    # Resolve commands using fixed OS paths where possible. Never shell-expand input.
    paths = {'networksetup':'/usr/sbin/networksetup','netstat':'/usr/sbin/netstat',
             'nmcli':'/usr/bin/nmcli','ip':'/usr/sbin/ip'}
    exe = args[0]
    if os.name == 'nt':
        root = os.environ.get('SystemRoot', r'C:\Windows')
        exe = os.path.join(root, 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe') if exe == 'powershell' else os.path.join(root,'System32','netsh.exe') if exe == 'netsh' else exe
    elif exe in paths:
        candidate = paths[exe]
        exe = candidate if os.path.isfile(candidate) else ('/usr/bin/ip' if exe=='ip' else candidate)
    try:
        p = subprocess.run([exe,*args[1:]], capture_output=True, text=True,
                           encoding='utf-8' if args[0]=='powershell' else None,
                           errors='replace', timeout=timeout, env=env, shell=False)
    except (OSError, subprocess.TimeoutExpired) as e: raise AdapterError(f'{args[0]}: {e}') from e
    if p.returncode: raise AdapterError(f'{args[0]} exit {p.returncode}: {p.stderr.strip() or p.stdout.strip()}')
    return p.stdout.strip()

def is_admin() -> bool:
    return bool(ctypes.windll.shell32.IsUserAnAdmin()) if os.name=='nt' else os.geteuid()==0

def inventory() -> list[dict]:
    stats = psutil.net_if_stats(); result=[]
    for name, addresses in psutil.net_if_addrs().items():
        s=stats.get(name); mac=None; v4=[]; v6=[]
        for a in addresses:
            if a.family==psutil.AF_LINK: mac=a.address
            elif a.family==socket.AF_INET:
                v4.append({'address':a.address,'netmask':a.netmask})
            elif a.family==socket.AF_INET6: v6.append({'address':a.address,'netmask':a.netmask})
        result.append({'name':name,'mac':mac,'up':s.isup if s else None,
                       'speed_mbps':s.speed if s and s.speed>0 else None,'mtu':s.mtu if s else None,
                       'ipv4':v4,'ipv6':v6})
    return result

@dataclasses.dataclass(frozen=True)
class Config:
    mode: str
    cidr: str | None = None
    gateway: str | None = None
    def __post_init__(self):
        if self.mode=='dhcp':
            if self.cidr or self.gateway: raise AdapterError('DHCP cannot include static address/gateway')
            return
        if self.mode!='static' or not self.cidr or '/' not in self.cidr: raise AdapterError('Use static IPv4/prefix or dhcp')
        try:
            a=ip.IPv4Interface(self.cidr)
            if a.ip.is_unspecified or a.ip.is_loopback or a.ip.is_multicast or a.ip.is_reserved or a.ip.is_link_local: raise ValueError('Unsupported host address')
            if a.network.prefixlen < 1 or (a.network.prefixlen<=30 and a.ip in (a.network.network_address,a.network.broadcast_address)): raise ValueError('Invalid host/prefix')
            if self.gateway:
                g=ip.IPv4Address(self.gateway)
                if g not in a.network or g==a.ip or g.is_unspecified or g.is_multicast or (a.network.prefixlen<=30 and g in (a.network.network_address,a.network.broadcast_address)): raise ValueError('Gateway must be another usable on-link host')
                object.__setattr__(self,'gateway',str(g))
            object.__setattr__(self,'cidr',str(a))
        except ValueError as e: raise AdapterError(str(e)) from e

def ps(script: str) -> Any:
    out=run(['powershell','-NoProfile','-NonInteractive','-Command',"$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); "+script])
    return json.loads(out) if out else None

def arr(x): return x if isinstance(x,list) else [] if x is None else [x]

def normalize_mac(s): return re.sub(r'[^0-9a-f]','',str(s or '').lower())

def selected(name):
    matches=[i for i in inventory() if i['name']==name]
    if len(matches)!=1: raise AdapterError('Interface missing or ambiguous; refresh inventory')
    i=matches[0]
    if not i['up'] or len(normalize_mac(i['mac']))!=12 or normalize_mac(i['mac'])=='000000000000': raise AdapterError('Only active interfaces with a MAC are eligible')
    if len(i['ipv4'])>1: raise AdapterError('Multiple IPv4 addresses: use OS settings, not this reference module')
    return i

def mac_services(text):
    result=[]; svc=None
    for line in text.splitlines():
        m=re.match(r'^\(\d+\)\s+(.+)$',line)
        if m: svc=m.group(1); continue
        if line.startswith('(*)'): svc=None
        m=re.match(r'^\(Hardware Port: (.+), Device: ([^)]+)\)$',line)
        if m and svc: result.append((svc,m.group(1),m.group(2))); svc=None
    return result

def mac_info(text):
    lines=text.splitlines(); mode='dhcp' if 'DHCP Configuration' in lines else 'static' if 'Manual Configuration' in lines else None
    fields=dict(line.split(': ',1) for line in lines if ': ' in line)
    gateway=fields.get('Router'); gateway=None if gateway in (None,'none','0.0.0.0','(null)') else gateway
    if mode=='static':
        if not fields.get('IP address') or not fields.get('Subnet mask'): raise AdapterError('Cannot read static address')
        c=Config(mode,str(ip.IPv4Interface(fields['IP address']+'/'+fields['Subnet mask'])),gateway)
    elif mode=='dhcp': c=Config(mode)
    else: raise AdapterError('Unsupported macOS IPv4 mode')
    client=fields.get('Client ID',''); client='' if client in ('none','(null)') else client
    return c,gateway,client

def inspect(name: str) -> dict:
    i=selected(name); system=platform.system(); meta={}; default=False
    if system=='Darwin':
        rows=[r for r in mac_services(run(['networksetup','-listnetworkserviceorder'])) if r[2]==name]
        if len(rows)!=1 or not re.search(r'ethernet|\blan\b|\b10/100/1000\b',rows[0][1],re.I) or rows[0][0].startswith(('-', '*')): raise AdapterError('Only unambiguous Ethernet network services supported')
        svc,port,_=rows[0]
        c,gateway,client=mac_info(run(['networksetup','-getinfo',svc]))
        extra=run(['networksetup','-getadditionalroutes',svc])
        if extra and 'no additional' not in extra.lower() and 'not any additional' not in extra.lower(): raise AdapterError('Custom routes unsupported')
        routes=run(['netstat','-rn','-f','inet'])
        default=bool(gateway) or any(l.split() and l.split()[0]=='default' and name in l.split() for l in routes.splitlines())
        meta={'service':svc,'port':port,'client_id':client}
    elif system=='Windows':
        rows=arr(ps("Get-NetAdapter -Physical | Select-Object Name,ifIndex,InterfaceGuid,MacAddress,MediaType | ConvertTo-Json -Compress"))
        rows=[r for r in rows if r['Name']==name and normalize_mac(r['MacAddress'])==normalize_mac(i['mac'])]
        if len(rows)!=1 or str(rows[0].get('MediaType','')).lower() not in ('802.3','ethernet','0'): raise AdapterError('Only physical Ethernet supported')
        r=rows[0]; idx=int(r['ifIndex']);
        if idx<=0: raise AdapterError('Invalid interface index')
        n=ps(f"$i={idx}; $a=Get-NetIPInterface -InterfaceIndex $i -AddressFamily IPv4; $b=@(Get-NetIPAddress -InterfaceIndex $i -AddressFamily IPv4 -ErrorAction SilentlyContinue | Select-Object IPAddress,PrefixLength,PrefixOrigin); $r=@(Get-NetRoute -InterfaceIndex $i -AddressFamily IPv4 | Select-Object DestinationPrefix,NextHop,RouteMetric); [pscustomobject]@{{dhcp=$a.Dhcp.ToString();addresses=$b;routes=$r}} | ConvertTo-Json -Depth 5 -Compress")
        routes=arr(n['routes']); defaults=[r for r in routes if r['DestinationPrefix']=='0.0.0.0/0']; default=bool(defaults)
        if len(defaults)>1 or any(r['DestinationPrefix']!='0.0.0.0/0' and r['NextHop']!='0.0.0.0' for r in routes): raise AdapterError('Complex routes unsupported')
        addrs=arr(n['addresses']);
        if len(addrs)>1: raise AdapterError('Multiple IPv4 addresses unsupported')
        if n['dhcp']=='Enabled': c=Config('dhcp')
        elif n['dhcp']=='Disabled' and len(addrs)==1 and addrs[0]['PrefixOrigin'] in ('Manual',1):
            c=Config('static',f"{addrs[0]['IPAddress']}/{addrs[0]['PrefixLength']}",defaults[0]['NextHop'] if default else None)
        else: raise AdapterError('Unsupported Windows IPv4 mode')
        meta={'index':idx,'guid':str(r['InterfaceGuid']),'gateway_metric':defaults[0]['RouteMetric'] if default else None}
    elif system=='Linux':
        if not (Path('/sys/class/net') / name / 'device').exists(): raise AdapterError('Only physical Ethernet supported')
        def nm(*args): return run(['nmcli','--escape','no',*args])
        if nm('-g','GENERAL.TYPE','device','show',name)!='ethernet': raise AdapterError('Only NetworkManager Ethernet supported')
        pairs=[l.split(':',1) for l in nm('-t','-f','UUID,DEVICE','connection','show','--active').splitlines()]
        ids=[p[0] for p in pairs if len(p)==2 and p[1]==name]
        if len(ids)!=1: raise AdapterError('Exactly one active NetworkManager profile required; unmanaged devices read-only')
        uid=str(uuid.UUID(ids[0])); fields={}
        for key in ('connection.type','connection.interface-name','ipv4.method','ipv4.addresses','ipv4.gateway','ipv4.routes','ipv4.routing-rules','ipv4.never-default','ipv4.route-table'):
            value=nm('-g',key,'connection','show','uuid',uid); fields[key]='' if value=='--' else value
        if fields['connection.type'] not in ('802-3-ethernet','ethernet') or fields['connection.interface-name']!=name: raise AdapterError('Profile must be Ethernet and explicitly bound to this interface')
        if fields['ipv4.routes'] or fields['ipv4.routing-rules'] or fields['ipv4.route-table'] not in ('','0','254'): raise AdapterError('Custom routing unsupported')
        m=fields['ipv4.method']; address=fields['ipv4.addresses']; gateway=fields['ipv4.gateway'] or None
        if m=='auto' and not address and not gateway: c=Config('dhcp')
        elif m=='manual': c=Config('static',address,gateway)
        else: raise AdapterError('Complex or unsupported NetworkManager IPv4 mode')
        routes=json.loads(run(['ip','-j','-4','route','show','table','all','dev',name]))
        default=bool(gateway) or any(r.get('dst')=='default' for r in routes)
        meta={'uuid':uid,'fields':fields}
    else: raise AdapterError('Unsupported OS for mutation')
    return {'system':system,'interface':name,'mac':normalize_mac(i['mac']),'config':dataclasses.asdict(c),'default_route':default,'meta':meta,'observed_ipv4':i['ipv4']}

def commands(state, cfg: Config, restoring=False):
    m=state['meta']; system=state['system']; a=ip.IPv4Interface(cfg.cidr) if cfg.cidr else None
    if system=='Darwin':
        if cfg.mode=='dhcp': return [['networksetup','-setdhcp',m['service'],m.get('client_id','')]]
        return [['networksetup','-setmanual',m['service'],str(a.ip),str(a.netmask),cfg.gateway or '0.0.0.0']]
    if system=='Windows':
        base=['netsh','interface','ipv4','set','address',f"name={int(m['index'])}",f"source={cfg.mode}"]
        if a: base += [f'address={a.ip}',f'mask={a.netmask}',f'gateway={cfg.gateway or "none"}']
        if restoring and cfg.gateway and m.get('gateway_metric') is not None: base += [f'gwmetric={int(m["gateway_metric"])}']
        return [base+['store=persistent']]
    if system=='Linux':
        uid=str(uuid.UUID(m['uuid'])); name=state['interface']
        base=['nmcli','connection','modify','uuid',uid,'ipv4.method','auto' if cfg.mode=='dhcp' else 'manual','ipv4.addresses',cfg.cidr or '', 'ipv4.gateway',cfg.gateway or '']
        return [base,['nmcli','--wait','25','connection','up','uuid',uid,'ifname',name]]
    raise AdapterError('Unknown backend')

def plan(name, cfg, allow_default_route=False):
    before=inspect(name)
    if (before['default_route'] or cfg.gateway or cfg.mode=='dhcp') and not allow_default_route: raise AdapterError('Default route exists or could be created: explicit --allow-default-route required')
    if cfg.gateway and before['system']=='Linux' and before['meta']['fields']['ipv4.never-default'] in ('yes','true','1'): raise AdapterError('Profile forbids default route; use OS settings')
    if cfg.cidr:
        a=ip.IPv4Interface(cfg.cidr)
        for i in inventory():
            if i['name']==name: continue
            for b in i['ipv4']:
                if b['netmask'] and a.network.overlaps(ip.IPv4Interface(b['address']+'/'+b['netmask']).network): raise AdapterError(f'Overlapping subnet with {i["name"]}; use OS settings')
    warnings=['May interrupt connectivity; local isolated Ethernet only. DNS/IPv6 not explicitly changed; DHCP or reconnect may affect effective DNS/routes. No duplicate-IP probe.']
    if cfg.cidr and not ip.IPv4Interface(cfg.cidr).ip.is_private: warnings.append('Non-private address: use only on authorized isolated network.')
    data={'before':before,'desired':dataclasses.asdict(cfg),'commands':commands(before,cfg),'allow_default_route':allow_default_route,'warnings':warnings}
    data['token']=hashlib.sha256(json.dumps(data,sort_keys=True).encode()).hexdigest()[:16]
    return data

def verify(name,cfg):
    last=None
    for _ in range(6):
        try:
            last=inspect(name)
            if last['config']==dataclasses.asdict(cfg):
                if cfg.mode=='dhcp': return 'DHCP_CONFIGURED_LEASE_UNVERIFIED'
                a=ip.IPv4Interface(cfg.cidr)
                if any(x['address']==str(a.ip) and x['netmask']==str(a.netmask) for x in last['observed_ipv4']): return 'STATIC_OBSERVED'
        except (AdapterError,ValueError) as e: last=str(e)
        time.sleep(1)
    raise AdapterError(f'Post-change verification failed: {last}')

def same_identity(a,b):
    if any(a[k]!=b[k] for k in ('system','interface','mac')): return False
    keys={'Darwin':('service','port'),'Windows':('index','guid'),'Linux':('uuid',)}[a['system']]
    return all(a['meta'][k]==b['meta'][k] for k in keys)

def save_backup(before, desired, directory=None):
    # New private directory. Never overwrite an existing arbitrary file.
    folder=Path(tempfile.mkdtemp(prefix='trace-nam-',dir=directory))
    path=folder/'snapshot.json'
    with path.open('x',encoding='utf-8') as f:
        if os.name!='nt': os.fchmod(f.fileno(),0o600)
        json.dump({'before':before,'desired':desired},f,indent=2); f.flush(); os.fsync(f.fileno())
    return path

def apply(name,cfg,token,allow_default_route=False,backup_dir=None):
    if not is_admin(): raise AdapterError('Administrator/root required; no automatic elevation')
    if os.environ.get('SSH_CONNECTION') or os.environ.get('SSH_CLIENT') or os.environ.get('SESSIONNAME','').upper().startswith('RDP'): raise AdapterError('Remote session detected; local console required')
    p=plan(name,cfg,allow_default_route)
    if token!=p['token']: raise AdapterError('Plan changed or token mismatch; preview again')
    before=p['before']; path=save_backup(before,p['desired'],backup_dir)
    print(f'Backup: {path}',file=sys.stderr,flush=True)
    # Recheck immediately before mutation; no atomic guarantee against OS changes.
    if inspect(name)!=before: raise AdapterError('Configuration changed; preview again')
    try:
        for cmd in p['commands']: run(cmd)
        status=verify(name,cfg)
        return {'status':status,'backup':str(path)}
    except Exception as exc:
        # A failed command can have partially applied. Only restore if target identity is still clear.
        try:
            now=inspect(name)
            if not same_identity(before,now): raise AdapterError('Adapter identity changed')
            old=Config(**before['config'])
            for cmd in commands(before,old,restoring=True): run(cmd)
            result=verify(name,old)
        except Exception as restore: raise AdapterError(f'CHANGE_FAILED; RESTORE_UNVERIFIED: {restore}; original: {exc}; backup: {path}') from exc
        raise AdapterError(f'CHANGE_FAILED; RESTORE_{result}: {exc}; backup: {path}') from exc

def main():
    parser=argparse.ArgumentParser(description=__doc__); sub=parser.add_subparsers(dest='action',required=True)
    sub.add_parser('list'); i=sub.add_parser('inspect'); i.add_argument('interface')
    for action in ('plan','apply'):
        p=sub.add_parser(action); p.add_argument('interface'); mode=p.add_mutually_exclusive_group(required=True); mode.add_argument('--static',metavar='IP/PREFIX'); mode.add_argument('--dhcp',action='store_true'); p.add_argument('--gateway'); p.add_argument('--allow-default-route',action='store_true')
        if action=='apply': p.add_argument('--confirm',required=True); p.add_argument('--backup-dir')
    a=parser.parse_args()
    try:
        if a.action=='list': result=inventory()
        elif a.action=='inspect': result=inspect(a.interface)
        else:
            cfg=Config('dhcp' if a.dhcp else 'static',a.static,a.gateway)
            result=plan(a.interface,cfg,a.allow_default_route) if a.action=='plan' else apply(a.interface,cfg,a.confirm,a.allow_default_route,a.backup_dir)
        print(json.dumps(result,indent=2,ensure_ascii=False)); return 0
    except (AdapterError,ValueError,KeyError,TypeError) as e: print(json.dumps({'error':str(e)},ensure_ascii=False),file=sys.stderr); return 2
if __name__=='__main__': raise SystemExit(main())
