; Diagnostic at the final station prompt position, just after normalizing
; the residual. The sealed ROM table lists EOS first and legal action IDs
; in tie order. Rows and original per-vocabulary scales stay in their banks.
    .assert ::STATION_ROWS >= 1 && ::STATION_ROWS <= 6, error, "invalid station head length"
    rep #$20
    .a16
    lda #$4843
    sta a:$1c10
    ldx #0
@station_copy_ids:
    lda a:station_ids,x
    sta f:STATION_ROW_IDS,x
    inx
    inx
    cpx #2*STATION_ROWS
    bne @station_copy_ids
    sep #$20
    .a8
.ifdef STATION_INDEXED
    projection_rows EW_ADDR, N_INPUT, 64, CLASS_RAW, EW_BANK, STATION_ROWS, 1
    scale_selected_rows CLASS_RAW, CLASS_LOGITS, ES_ADDR, ES_BANK, N_M, N_E, 9, STATION_ROWS, 1, 1
.else
    projection EW_ADDR, N_INPUT, 64, CLASS_RAW, EW_BANK, 512
    scale_rows CLASS_RAW, CLASS_LOGITS, ES_ADDR, ES_BANK, N_M, N_E, 9, 512, 1
.endif
    rep #$20
    .a16
    ldx #0
@station_choice:
.ifdef STATION_INDEXED
    lda a:CLASS_LOGITS,x
.else
    lda f:STATION_ROW_IDS,x
    asl a
    tay
    lda a:CLASS_LOGITS,y
.endif
    sta f:$7e3720,x
    eor #$8000
    cpx #0
    beq @station_better
    cmp a:$1c12
    bcc @station_next
    beq @station_next
@station_better:
    sta a:$1c12
    lda f:STATION_ROW_IDS,x
    sta a:$1c14
@station_next:
    inx
    inx
    cpx #2*STATION_ROWS
    bne @station_choice
    inc a:$0004
    sep #$20
    .a8
    lda #1
    sta a:$0010
    jmp done
    .byte "STATION-HEAD-IDS",0
station_ids: .res 2*::STATION_ROWS
