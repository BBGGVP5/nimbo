"""Deterministic source regressions for the asynchronous startup diagnosis path.
Not an execution of Swift, NetworkExtension, an iOS extension, or a simulator.
"""
from pathlib import Path
import sys,unittest
ROOT=Path(__file__).resolve().parents[3]
IOS=ROOT/'iosApp'
sys.dont_write_bytecode=True
sys.path.insert(0,str(IOS/'build/universal-redesign/python-deps'))
from tree_sitter import Parser,Language
import tree_sitter_swift
PARSER=Parser(Language(tree_sitter_swift.language()))
def read(path):return path.read_text(encoding='utf-8-sig')
def function(path,name):
 tree=PARSER.parse(read(path).encode())
 def find(node):
  if node.type=='function_declaration':
   identifier=node.child_by_field_name('name')
   if identifier and identifier.text.decode()==name:return node.text.decode()
  for child in node.children:
   value=find(child)
   if value:return value
 result=find(tree.root_node)
 assert result, name
 return result
CONTROLLER=IOS/'Nimbo/VpnController.swift'
BASELINE=Path(__file__).parent/'startup-baseline/VpnController.swift'
class StartupDiagnosisSourceRegression(unittest.TestCase):
 def test_pending_lookup_does_not_emit_failure_before_recovery_can_be_observed(self):
  # Reproduction: connecting -> disconnected -> request last error -> connected
  # -> callback. Publishing .failed at step 2 sends RootView's error toast even
  # though the callback guard correctly rejects the response at step 4.
  body=function(CONTROLLER,'reportUnexpectedDisconnect')
  self.assertNotIn('state = .failed',body)
  self.assertIn('state = .connecting',body)
  self.assertIn('let attempt = startAttempt.generation',body)
  self.assertIn('connection.fetchLastDisconnectError',body)
  self.assertIn('self.applyDisconnectError(error, attempt: attempt, connection: connection)',body)
 def test_success_and_recovery_are_checked_before_any_terminal_error_is_published(self):
  body=function(CONTROLLER,'applyDisconnectError')
  before=body.split('state = .failed',1)[0]
  self.assertIn('startAttempt.acceptsDisconnectError(for: attempt)',before)
  self.assertIn('connection === manager?.connection',before)
  self.assertIn('connection.status == .disconnected || connection.status == .invalid',before)
  self.assertIn('synchronizeStatus()',before)
  self.assertRegex(function(CONTROLLER,'synchronizeStatus'),r'case \.connected:\s+startAttempt.invalidate\(\)\s+state = \.connected')
 def test_real_nil_and_system_errors_still_publish_and_log(self):
  body=function(CONTROLLER,'applyDisconnectError')
  self.assertEqual(body.count('state = .failed'),2)
  self.assertIn('iOS не сообщила причину',body)
  self.assertIn('errorPresentation(defaultCode: "IOS_TUNNEL_DROPPED", error: error)',body)
  self.assertIn('message: presentation.message',body)
  self.assertIn('NimboDiagnostics.shared.record',body)
  self.assertNotIn('NimboSigningReport',body)
 def test_permission_signature_mapping_and_readiness_are_unchanged(self):
  for name in ['errorPresentation','fail','prepare','applyDisconnectError']:
   self.assertEqual(function(CONTROLLER,name),function(BASELINE,name),name)
 def test_pending_diagnosis_remains_polled_and_bounded(self):
  body=function(CONTROLLER,'synchronizeStatus')
  self.assertIn('case .reportFailure:\n                reportUnexpectedDisconnect()',body)
  self.assertIn('case .preserveFailure:\n                break',body)
  self.assertIn('scheduleStatusPollIfNeeded()',body)
  poll=function(CONTROLLER,'scheduleStatusPollIfNeeded')
  self.assertIn('if waited > 30',poll)
  self.assertIn('IOS_VPN_START_TIMEOUT',poll)
  self.assertEqual(poll,function(BASELINE,'scheduleStatusPollIfNeeded'))
 def test_cancel_invalidates_lookup_before_preference_await(self):
  body=function(CONTROLLER,'disconnect')
  self.assertLess(body.index('startAttempt.invalidate()'),body.index('await'))
  policy=IOS/'Nimbo/NimboVpnStartAttempt.swift'
  self.assertIn('generation &+= 1',function(policy,'invalidate'))
  self.assertIn('phase = .inactive',function(policy,'invalidate'))
  self.assertIn('generation == token && phase == .reportingFailure',function(policy,'acceptsDisconnectError'))
 def test_retry_and_recovered_progress_cannot_accept_old_diagnosis(self):
  body=function(CONTROLLER,'connect')
  self.assertLess(body.index('startAttempt.begin()'),body.index('try await stageConfiguration'))
  policy=IOS/'Nimbo/NimboVpnStartAttempt.swift'
  self.assertIn('generation &+= 1',function(policy,'begin'))
  self.assertIn('phase = .preparing',function(policy,'begin'))
  self.assertIn('if phase == .reportingFailure { generation &+= 1 }',function(policy,'observedProgress'))
 def test_late_callback_cannot_replace_timeout_with_an_old_system_error(self):
  timeout=function(CONTROLLER,'scheduleStatusPollIfNeeded').split('if waited > 30 {',1)[1].split('return',1)[0]
  self.assertLess(timeout.index('startAttempt.invalidate()'),timeout.index('state = .failed'))
  self.assertIn('IOS_VPN_START_TIMEOUT',timeout)
  apply=function(CONTROLLER,'applyDisconnectError')
  self.assertLess(apply.index('startAttempt.acceptsDisconnectError(for: attempt)'),apply.index('errorPresentation('))
 def test_new_controller_has_no_new_swift_grammar_errors(self):
  def errors(path):
   found=[]
   def visit(node):
    if node.type=='ERROR' or node.is_missing:found.append(node.text.decode())
    for child in node.children:visit(child)
   visit(PARSER.parse(read(path).encode()).root_node)
   return found
  self.assertEqual(errors(CONTROLLER),errors(BASELINE))
if __name__=='__main__':unittest.main()
