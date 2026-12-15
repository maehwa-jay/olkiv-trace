import unittest
from unittest.mock import patch
import tempfile
from pathlib import Path
import network_adapter as n

BASE={'system':'Darwin','interface':'en5','mac':'001122334455','config':{'mode':'dhcp','cidr':None,'gateway':None},'default_route':False,'meta':{'service':'USB 10/100/1000 LAN','port':'USB LAN','client_id':''},'observed_ipv4':[]}
class TestAdapter(unittest.TestCase):
    def test_valid(self):
        for x in ('2.0.0.100/24','10.10.20.1/16','192.168.1.1/24','172.16.1.1/20','192.168.1.0/31'):
            self.assertEqual(n.Config('static',x).cidr,x)
    def test_invalid(self):
        for x in ('127.0.0.1/24','224.0.0.1/24','192.168.1.0/24','192.168.1.255/24','x/24','::1/64','192.168.1.3/0','192.168.1.3'):
            with self.subTest(x=x), self.assertRaises(n.AdapterError): n.Config('static',x)
    def test_gateway(self):
        for g in ('192.168.2.1','192.168.1.10','192.168.1.255'):
            with self.assertRaises(n.AdapterError): n.Config('static','192.168.1.10/24',g)
        self.assertEqual(n.Config('static','192.168.1.10/24','192.168.1.1').gateway,'192.168.1.1')
    def test_dhcp_conflict(self):
        with self.assertRaises(n.AdapterError): n.Config('dhcp','10.0.0.2/24')
    def test_mac_mapping(self):
        txt='An asterisk denotes that a network service is disabled.\n(1) Wi-Fi\n(Hardware Port: Wi-Fi, Device: en0)\n(2) USB LAN\n(Hardware Port: USB LAN, Device: en5)\n(*) Other\n(Hardware Port: Ethernet, Device: en8)'
        self.assertEqual(n.mac_services(txt),[('Wi-Fi','Wi-Fi','en0'),('USB LAN','USB LAN','en5')])
    def test_mac_info(self):
        c,g,d=n.mac_info('Manual Configuration\nIP address: 2.0.0.100\nSubnet mask: 255.255.255.0\nRouter: none')
        self.assertEqual(c.cidr,'2.0.0.100/24'); self.assertIsNone(g)
        self.assertEqual(n.mac_info('DHCP Configuration\nClient ID: abc')[2],'abc')
    def test_commands(self):
        c=n.Config('static','2.0.0.100/24')
        self.assertEqual(n.commands(BASE,c)[0][-2:],['255.255.255.0','0.0.0.0'])
        w={**BASE,'system':'Windows','meta':{'index':12,'guid':'x'}}
        self.assertIn('gateway=none',n.commands(w,c)[0]); self.assertIn('name=12',n.commands(w,c)[0])
        l={**BASE,'system':'Linux','meta':{'uuid':'12345678-1234-1234-1234-123456789abc'}}
        self.assertIn('manual',n.commands(l,c)[0]); self.assertIn('auto',n.commands(l,n.Config('dhcp'))[0])
    @patch('network_adapter.inventory',return_value=[])
    @patch('network_adapter.inspect',return_value=BASE)
    def test_plan(self,*_):
        c=n.Config('static','2.0.0.100/24'); a=n.plan('en5',c)
        self.assertEqual(a,n.plan('en5',c)); self.assertTrue(a['warnings'])
        with self.assertRaises(n.AdapterError): n.plan('en5',n.Config('dhcp'))
        self.assertEqual(n.plan('en5',n.Config('dhcp'),True)['desired']['mode'],'dhcp')
    @patch('network_adapter.inventory',return_value=[{'name':'en0','ipv4':[{'address':'2.0.0.1','netmask':'255.255.255.0'}]}])
    @patch('network_adapter.inspect',return_value=BASE)
    def test_overlap(self,*_):
        with self.assertRaises(n.AdapterError): n.plan('en5',n.Config('static','2.0.0.100/24'))
    @patch('network_adapter.is_admin',return_value=False)
    @patch('network_adapter.run')
    def test_no_privilege(self,run,*_):
        with self.assertRaises(n.AdapterError): n.apply('en5',n.Config('dhcp'),'x')
        run.assert_not_called()
    @patch('network_adapter.is_admin',return_value=True)
    @patch('network_adapter.plan',return_value={'token':'valid'})
    @patch('network_adapter.run')
    def test_bad_token(self,run,*_):
        with self.assertRaises(n.AdapterError): n.apply('en5',n.Config('dhcp'),'wrong')
        run.assert_not_called()
    @patch('network_adapter.is_admin',return_value=True)
    @patch('network_adapter.inventory',return_value=[])
    @patch('network_adapter.inspect',return_value=BASE)
    @patch('network_adapter.run')
    @patch('network_adapter.verify',return_value='STATIC_OBSERVED')
    def test_apply_mock(self,verify,run,*_):
        c=n.Config('static','2.0.0.100/24'); p=n.plan('en5',c)
        with tempfile.TemporaryDirectory() as d:
            res=n.apply('en5',c,p['token'],backup_dir=d)
            self.assertTrue(Path(res['backup']).exists()); self.assertEqual(res['status'],'STATIC_OBSERVED')
        run.assert_called_once_with(p['commands'][0]); verify.assert_called_once()
    @patch('network_adapter.is_admin',return_value=True)
    @patch('network_adapter.inventory',return_value=[])
    @patch('network_adapter.inspect',return_value=BASE)
    @patch('network_adapter.run',side_effect=[n.AdapterError('failed'),''])
    @patch('network_adapter.verify',return_value='DHCP_CONFIGURED_LEASE_UNVERIFIED')
    def test_restore_mock(self,verify,run,*_):
        c=n.Config('static','2.0.0.100/24'); p=n.plan('en5',c)
        with tempfile.TemporaryDirectory() as d, self.assertRaisesRegex(n.AdapterError,'RESTORE_DHCP_CONFIGURED'):
            n.apply('en5',c,p['token'],backup_dir=d)
        self.assertEqual(run.call_count,2)
    def test_inventory(self):
        self.assertIsInstance(n.inventory(),list)
if __name__=='__main__': unittest.main()
