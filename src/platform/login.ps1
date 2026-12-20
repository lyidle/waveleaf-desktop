# Called only when a user opts into or out of priority login.
$ErrorActionPreference = 'Stop'
$name = $env:WAVELEAF_LOGIN_ID
$exe = $env:WAVELEAF_LOGIN_EXE
if ($name -notmatch '^dev\.waveleaf\.login\.[0-9a-f]{16}$' -or !(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Invalid installation' }
$scheduler = New-Object -ComObject 'Schedule.Service'
$scheduler.Connect()
$root = $scheduler.GetFolder('\')
$user = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$existing = $root.GetTasks(1) | Where-Object { $_.Name -eq $name }
if ($existing) {
    $definition = $existing.Definition
    if ($definition.Actions.Count -ne 1 -or $definition.Actions.Item(1).Path -ne $exe -or $definition.Actions.Item(1).Arguments -ne '--login-early') { throw 'Unrelated task' }
}
if ($env:WAVELEAF_LOGIN_ON -eq '1') {
    $task = $scheduler.NewTask(0)
    $task.RegistrationInfo.Description = 'Waveleaf'
    $task.Principal.UserId = $user
    $task.Principal.LogonType = 3
    $task.Principal.RunLevel = 0
    $task.Settings.Priority = 3
    $task.Settings.ExecutionTimeLimit = 'PT0S'
    $task.Settings.DisallowStartIfOnBatteries = $false
    $task.Settings.StopIfGoingOnBatteries = $false
    $task.Settings.MultipleInstances = 2
    $trigger = $task.Triggers.Create(9)
    $trigger.UserId = $user
    $action = $task.Actions.Create(0)
    $action.Path = $exe
    $action.Arguments = '--login-early'
    [void]$root.RegisterTaskDefinition($name, $task, 6, $user, $null, 3)
} elseif ($existing) {
    $root.DeleteTask($name, 0)
}
