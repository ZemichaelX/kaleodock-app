# Whether the bell's list was ever empty in the frames of one opening
# (KD-640). Apart from the recording, so it can be tried on kept frames.
# $Frames: At (ms) and Pixels (a strip of the card, BellRows.cs), in order,
# the first one with the panel in it first. Throws NOT JUDGED for what can't
# be told; a fault is in Empty.
function Read-BellList([object[]]$Frames, [int]$Width, [int]$Height, [int]$Bare, [int]$From) {
    # Over blue the quiet rows stand out by 14, the list by 21 (job 161435539535).
    $limit = 4.0
    $began = $Frames[0].At
    $read = @(for ($i = 0; $i -lt $Frames.Count; $i++) {
            [pscustomobject]@{ Frame = $i; At = $Frames[$i].At - $began; Stands = [KaleoCi.BellRows]::Look($Frames[$i].Pixels, $Width, $Height, $Bare, $From) }
        })
    $series = @($read | ForEach-Object { "$($_.At.ToString('0')):$($_.Stands.ToString('0.0'))" }) -join ' '

    # Both must be readable, and different: the rows first, the list at the end.
    $rows = @($read | Where-Object { $_.At -ge 200 -and $_.At -le 400 } | Sort-Object Stands)
    if (-not $rows.Count) { throw "NOT JUDGED: no frame of the quiet rows; ms:stands out $series" }
    $rows = $rows[[int][Math]::Floor($rows.Count / 2)]
    $list = $read[-1]
    if ($rows.Stands -lt 8 -or $list.Stands -lt 8) {
        throw "NOT JUDGED: the quiet rows stand out by $($rows.Stands.ToString('0.0')), the list by $($list.Stands.ToString('0.0')) (at least 8 each); ms:stands out $series"
    }
    $apart = [KaleoCi.BellRows]::Apart($Frames[$rows.Frame].Pixels, $Frames[$list.Frame].Pixels)
    if ($apart -lt 1.5) { throw "NOT JUDGED: the list never took the quiet rows' place (they differ by $($apart.ToString('0.0')))" }

    # The panel itself fades in, its rows with it: those first frames are
    # counted apart, up to 250 ms.
    $in = 0
    while ($in -lt $read.Count -and $read[$in].Stands -lt $limit -and $read[$in].At -le 250) { $in++ }
    $judged = @($read[$in..($read.Count - 1)])
    # Enough frames, and none missing where the list takes the rows' place. An
    # empty one that was seen stays a fault, whatever else was missed.
    $mid = @($read | Where-Object { $_.At -ge 300 -and $_.At -le 1300 })
    $step = 0.0
    for ($i = 1; $i -lt $mid.Count; $i++) { $step = [Math]::Max($step, $mid[$i].At - $mid[$i - 1].At) }
    $empty = @($judged | Where-Object { $_.Stands -lt $limit })
    if (-not $empty.Count -and ($mid.Count -lt 12 -or $step -gt 100 -or $read[-1].At -lt 1300)) {
        throw "NOT JUDGED: $($mid.Count) frames from 300 to 1300 ms after the panel's first one (at least 12), at most $($step.ToString('0')) ms apart (100 allowed), the last at $($read[-1].At.ToString('0')) ms; ms:stands out $series"
    }
    return [pscustomobject]@{
        Looked = $judged.Count; Fading = $in; FadedBy = $judged[0].At; Limit = $limit
        Lowest = $judged | Sort-Object Stands | Select-Object -First 1
        Rows = $rows.Stands; List = $list.Stands; Step = $step; Series = $series
        Empty = $empty
    }
}
