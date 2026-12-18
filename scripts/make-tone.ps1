# Genera un WAV de prueba: 2s, 16kHz, mono, 16-bit PCM.
$rate = 16000
$n = $rate * 2
$data = $n * 2
$ms = [System.IO.MemoryStream]::new()
$w = [System.IO.BinaryWriter]::new($ms)
$w.Write([Text.Encoding]::ASCII.GetBytes('RIFF'))
$w.Write([int](36 + $data))
$w.Write([Text.Encoding]::ASCII.GetBytes('WAVE'))
$w.Write([Text.Encoding]::ASCII.GetBytes('fmt '))
$w.Write([int]16)                  # chunk size
$w.Write([uint16]1)                # PCM (2 bytes)
$w.Write([uint16]1)                # mono (2 bytes)
$w.Write([int]$rate)
$w.Write([int]($rate * 2))
$w.Write([uint16]2)                # block align (2 bytes)
$w.Write([uint16]16)               # bits (2 bytes)
$w.Write([Text.Encoding]::ASCII.GetBytes('data'))
$w.Write([int]$data)
for ($i = 0; $i -lt $n; $i++) { $w.Write([int16]([math]::Sin($i / 10.0) * 5000)) }
$w.Flush()
[IO.File]::WriteAllBytes('test-tone.wav', $ms.ToArray())
Write-Host ("wav bytes: " + $ms.Length)
