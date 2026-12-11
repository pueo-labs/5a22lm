; Compact textbook PPU dot. The host fills the two contiguous weight
; matrices and their input vectors in the marked payload before reset.
; Copy each vector to WRAM once. Each row returns a signed 24-bit sum.
.p816
.smart
.include "hw.inc"
.ifdef NIGHT_ENTRY
.include "night_beam.inc"
.endif
.segment "CODE"
.ifdef FIRST_LAYER
    jmp layer_body
.ifdef TERMINAL_INPUT
    ; All layer banks reach the editor through this fixed bank-zero entry.
    jmp edit_again
.ifdef ACTION_INPUT
    jmp action_next_entry
.endif
.elseif .defined(NIGHT_ENTRY)
    jmp abort_night
    jmp start_night
    jmp describe_night
    jmp resume_night
.endif
.endif

; At these boundaries the accumulator is disposable. Leave an interrupted
; matrix only after the NMI has returned with all caller registers restored.
.macro check_edit
.ifdef KEYBOARD_MODEL
    sep #$20
    .a8
    lda f:$7e3205
    beq :+
    jml f:$008003
:
.endif
.endmacro

; Select the instruction addressing mode as well as the register address.
; WRAM operands are valid in both cartridge mirrors.
.ifdef WRAM_DP
.define MAC_WORD_PORT a:$211a
.define MAC_A a:$211b
.define MAC_B a:$211c
.define PRODUCT_LOW a:$2134
.define PRODUCT_MID a:$2135
.define LATCH_HV a:$2137
.define HCOUNT a:$213c
.define VCOUNT a:$213d
.define ACC_LOW z:$12
.define ACC_MID z:$13
.define ACC_HIGH z:$14
.define RESULT_INDEX_LOW z:$18
.define RESULT_INDEX_HIGH z:$19
.define CORRECTION_LOW z:$1a
.define CORRECTION_HIGH z:$1b
.else
.define MAC_WORD_PORT z:$1a
.define MAC_A z:$1b
.define MAC_B z:$1c
.define PRODUCT_LOW z:$34
.define PRODUCT_MID z:$35
.ifdef CALLER_STATE
; Timing marks run in the caller, where D belongs to the display.
.define LATCH_HV a:$2137
.define HCOUNT a:$213c
.define VCOUNT a:$213d
.else
.define LATCH_HV z:$37
.define HCOUNT z:$3c
.define VCOUNT z:$3d
.endif
.define ACC_LOW a:$0012
.define ACC_MID a:$0013
.define ACC_HIGH a:$0014
.define RESULT_INDEX_LOW a:$0018
.define RESULT_INDEX_HIGH a:$0019
.define CORRECTION_LOW a:$001a
.define CORRECTION_HIGH a:$001b
.endif

.proc rti_stub
    rti
.endproc

.ifdef TIMED
; Native NMI. DBR selects a system bank on both reset paths. Preserve A and
; flags. The counter advances at VBlank (line 225 in this non-overscan ROM).
.proc count_nmi
    rep #$20
    .a16
    pha
    sep #$20
    .a8
    lda a:$4210
    rep #$20
    .a16
    inc a:$0020
    pla
    rti
.endproc

; Capture the same NMI count on both sides of the latch/register reads.
; If a VBlank intervenes, take a fresh sample. X indexes a 7-byte record.
.proc mark
    .a8
    .i16
again:
    rep #$20
    .a16
    lda a:$0020
    sta a:$0030,x
    sep #$20
    .a8
    lda a:$213f
    lda LATCH_HV
    lda HCOUNT
    sta a:$0032,x
    lda HCOUNT
    sta a:$0033,x
    lda VCOUNT
    sta a:$0034,x
    lda VCOUNT
    sta a:$0035,x
    lda a:$213f
    sta a:$0036,x
    rep #$20
    .a16
    lda a:$0030,x
    cmp a:$0020
    sep #$20
    .a8
    bne again
    rts
.endproc
.endif

.ifdef SCALED
.include "projection_scale.inc"
.include "embedding.inc"
.ifdef FROM_TOKEN
.include "rms64.inc"
Q_M = N_M
Q_E = N_E
.include "rope64.inc"
.if ::TOKEN_POSITION = 0
.include "bos_attention.inc"
.endif
.endif
.endif

.macro projection weights, vector, width, result, data_bank, rows
.local copy, row, term, positive, sign, keep, negative, correction
    .a8
    .i16
    ldy #0
.ifdef WORDMAC
    ldx #0
.endif
copy:
    lda vector,y
.ifdef WORDMAC
    sta a:$0700,x
    inx
    lda #0
    sta a:$0700,x
    inx
.else
    sta a:$0700,y
.endif
    iny
    cpy #width
    bne copy
.ifdef BANKED
    lda #data_bank
    pha
    plb
.endif
.ifdef CHAIN
    ; With the same cyclic seed, the zero-weight pass gives exactly E.
    ; Accumulate -E once per input. Its magnitude is at most width*128.
    lda a:$0700 + width - 1
    sta MAC_B
    ldy #0
    stz CORRECTION_LOW
    stz CORRECTION_HIGH
correction:
    stz MAC_A
    lda a:$0700,y
    sta MAC_B
    rep #$20
    .a16
    lda CORRECTION_LOW
    sec
    sbc PRODUCT_MID
    sta CORRECTION_LOW
    sep #$20
    .a8
    iny
    cpy #width
    bne correction
.endif
    ldx #0
    stz RESULT_INDEX_LOW
    stz RESULT_INDEX_HIGH
row:
    check_edit
.ifdef CHAIN
    lda a:$0700 + width - 1
    sta MAC_B
    rep #$20
    .a16
    lda CORRECTION_LOW
    sta ACC_LOW
    sep #$20
    .a8
.else
    stz ACC_LOW
    stz ACC_MID
.endif
    stz ACC_HIGH
    ldy #0
.ifdef WORDMAC
    ; Seed old=0. Each 16-bit activation store leaves it zero for the next MAC.
    stz MAC_B
.endif
term:
.ifdef WORDMAC
    rep #$20
    .a16
    lda weights,x
    sta MAC_WORD_PORT
    lda a:$0700,y
    sta MAC_B
    lda ACC_LOW
    clc
    adc PRODUCT_MID
.elseif .defined(CHAIN)
    lda weights,x
    sta MAC_A
    lda a:$0700,y
    sta MAC_B
    rep #$20
    .a16
    lda ACC_LOW
    clc
    adc PRODUCT_MID
.else
    lda a:$0700,y
    sta MAC_A
    bpl positive
    lda #$ff
    bra sign
positive:
    lda #0
sign:
    sta MAC_A
    lda weights,x
    sta MAC_B
    rep #$20
    .a16
    lda ACC_LOW
    clc
    adc PRODUCT_LOW
.endif
    sta ACC_LOW
    sep #$20
    .a8
    bvc keep
    ; N after the 16-bit add determines the direction of signed overflow.
    bmi negative
    dec a:$0014
    bra keep
negative:
    inc a:$0014
keep:
    inx
    iny
.ifdef WORDMAC
    inx
    iny
    cpy #width*2
.else
    cpy #width
.endif
    bne term
    ldy a:$0018
    rep #$20
    .a16
    lda ACC_LOW
    sta result,y
    sep #$20
    .a8
    lda ACC_HIGH
    sta result+2,y
    iny
    iny
    iny
    sty a:$0018
    cpy #rows*3
    bne row
.ifdef BANKED
.ifndef CALLER_STATE
    phk
    plb
.endif
.endif
.endmacro

.ifdef CALLER_STATE
; Each matrix accepts the caller's display page and arbitrary system DBR.
; Switch to the code bank for the ROM vector copy, then the projection
; selects its packed weight bank. Restore both caller registers on return.
.macro callable_matrix name, weights, vector, width, result, data_bank
.proc name
    .a8
    .i16
    phd
    phb
    phk
    plb
    rep #$20
    .a16
.ifdef WRAM_DP
    lda #0
.else
    lda #$2100
.endif
    tcd
    sep #$20
    .a8
    projection weights, vector, width, result, data_bank, 64
    plb
    pld
    rts
.endproc
.endmacro
callable_matrix call_wq, WQ_ADDR, xq, 64, $0400, WQ_BANK
callable_matrix call_w2, W2_ADDR, x2, 172, $04c0, W2_BANK

; Save actual returned registers through long addresses, even if DBR is
; wrong. The records are outside both timed regions.
.macro record_caller slot
    ldx #slot
    rep #$20
    .a16
    phd
    pla
    sta f:$7e0060,x
    sep #$20
    .a8
    phb
    pla
    sta f:$7e0062,x
.endmacro
.endif

.ifdef BOS_LAYER
.include "bos_ff.inc"
.endif

.ifdef FIRST_LAYER
.if ::FIRST_LAYER < 2
CACHE_BASE = $7e4000 + FIRST_LAYER * 256 * 68
.else
CACHE_BASE = $7f0000 + (FIRST_LAYER - 2) * 256 * 68
.endif
    .assert .bankbyte(CACHE_BASE) = .bankbyte(CACHE_BASE + 256 * 68 - 1), error, "KV layer crosses bank"
.endif

.ifdef SEQUENCE
.include "sequence_attention.inc"
.endif

.ifdef NIGHT_OUTPUT
.include "radio_sampler.inc"
.endif
.ifdef DRY_OUTPUT
.include "dry_sampler.inc"
.endif

.ifdef PREFIX_LENGTH
.include "rom_prefix.inc"
.endif

.if .defined(TERMINAL_INPUT) .or .defined(NIGHT_ENTRY)
; Native VBlank may interrupt a matrix with any accumulator width, direct
; page or weight bank. Only read system I/O and the saved input bit here.
.proc terminal_nmi
    rep #$20
    .a16
    pha
    sep #$20
    .a8
    lda f:$004210
.ifdef NIGHT_ENTRY
    sweep_beam
.endif
    ; At the leading edge VBlank can precede the automatic joypad read.
    ; Leave without sampling if a delayed NMI already missed this VBlank.
@poll_start:
    lda f:$004212
    bmi :+
    jmp @return
:
    and #1
    beq @poll_start
@auto_read:
    lda f:$004212
    and #1
    bne @auto_read
.ifdef NIGHT_ENTRY
    rep #$20
    .a16
    lda f:$004218
    eor f:$7e3312
    and f:$004218
    pha
    lda f:$004218
    sta f:$7e3312
    pla
    bit #$0f00
    beq @file
    lda f:$7e3302
    eor #1
    sta f:$7e3302
    ; Only the two cursor tiles change. Mode 1 BG3 is resident at word $0400.
    lda #$06c2
    sta f:$002116
    lda f:$7e3302
    beq @first
    lda #0
    bra @paint
@first:
    lda #$201b
@paint:
    sta f:$002118
    eor #$201b
    pha
    lda #$0702
    sta f:$002116
    pla
    sta f:$002118
    ; A direction consumes this edge, just as it does in the watch input loop.
    bra @return
@file:
    ; A filing button or B always wins a simultaneous flash.
    bit #$9080
    bne @file_or_back
    bit #$4000
    beq @file_or_back
    rep #$10
    .i16
    phx
    lda f:$7e3310
    and #$0070
    ora f:$7e33c6
    tax
    lda f:flash_steps,x
    sta f:$7e33c6
    lsr a
    clc
    adc #$20c0
    pha
    lda #$06bd
    sta f:$002116
    pla
    sta f:$002118
    plx
    bra @return
@file_or_back:
    bit #$1080
    sep #$20
    .a8
    beq @back
    lda #2
    sta f:$7e3205
    bra @return
@back:
.endif
    lda f:$004219
    and #$80
    beq @released
    lda f:$7e3204
    bne @return
    lda #1
    sta f:$7e3205
    bra @return
@released:
    lda #0
    sta f:$7e3204
@return:
    rep #$20
    .a16
    pla
    rti
.endproc
.ifdef NIGHT_ENTRY
; Eight sweep intervals. Four flashes alternate the two ends of the beam.
; State is twice the displayed tile offset. A miss and a win allow a new run.
flash_steps:
.repeat 8, phase
    .repeat 8, step
        .if step = 1 .or step = 3
            .if phase = 0 .or phase = 7
                .word (step+1)*2
            .else
                .word 10
            .endif
        .elseif phase = 3 .or phase = 4
            .if step = 2
                .word 6
            .else
                .word 2
            .endif
        .else
            .word 10
        .endif
    .endrepeat
.endrepeat
.endif
.endif

.proc reset
    sei
    clc
    xce
    cld
    rep #$30
    .a16
    .i16
.ifdef NIGHT_ENTRY
.ifdef FASTPATH
    sep #$20
    .a8
    lda #1
    sta MEMSEL
    jml f:$8f8000
.else
    jml f:$0f8000
.endif
night_entry:
    rep #$30
    .a16
    .i16
    phk
    plb
    lda #0
    tcd
    stx a:SEQ_TOKEN
    sty a:SEQ_PREFIX_LEN
    stz a:$0010
    lda #$0080
    sta f:$7e3204
    sep #$20
    .a8
    lda #$81
    sta NMITIMEN
    rep #$20
    .a16
.endif
.ifdef TERMINAL_INPUT
    stz a:$1f70
edit_entry:
    rep #$30
    .a16
    .i16
    phk
    plb
.endif
.ifndef NIGHT_ENTRY
    ldx #$01ff
    txs
.endif
.ifdef TERMINAL_INPUT
    sep #$20
    .a8
    stz NMITIMEN
    rep #$20
    .a16
    stz a:$1f42
.ifdef ACTION_INPUT
    lda #0
    sta f:$7e38b0
    sta f:$7e38b2
    sta f:$7e38b4
    sta f:$7e38b6
.endif
    lda #0
    tcd
.ifdef ACTION_INPUT
    sep #$20
    .a8
    lda #1
    sta a:$420d
    jsl f:$8e8000
.else
    jsl f:$0e8000
.endif
.ifdef ACTION_INPUT
    rep #$30
    .a16
    .i16
    lda a:SEQ_PREFIX_LEN
    asl a
    tax
@copy_prompt:
    dex
    dex
    lda a:$1f76,x
    sta f:$7e3900,x
    cpx #0
    bne @copy_prompt
action_next:
    rep #$30
    .a16
    .i16
    ldx #$01ff
    txs
    lda #0
    tcd
.endif
    rep #$30
    .a16
    .i16
    phk
    plb
    stz a:$0010
    lda #$0080
    sta f:$7e3204
    sep #$20
    .a8
    lda #$81
    sta a:$4200
    rep #$20
    .a16
.endif
.ifdef WRAM_DP
    lda #0
.else
    lda #$2100
.endif
    tcd
.ifdef SEQUENCE
.ifdef ACTION_INPUT
    ; Only a confirmed follow-up reaches here with a resident prefix. Later
    ; speculative phrase slots get overwritten as new observations advance.
    lda f:$7e38b6
    sta a:SEQ_POS
.else
    stz a:SEQ_POS
.endif
    stz a:SEQ_HEADS_DONE
    .if ::FIRST_LAYER = 0
.if .not (.defined(TERMINAL_INPUT) .or .defined(NIGHT_ENTRY))
        lda seq_prompt_len
        sta a:SEQ_PREFIX_LEN
.endif
    .endif
    lda #$ffff
    sta a:SEQ_CRC
    stz a:$0004
.ifndef NIGHT_ENTRY
    lda #INPUT_TOKEN
    sta a:SEQ_TOKEN
.endif
.ifdef PREFIX_LENGTH
    jsr restore_scene_prefix
.endif
.endif
    sep #$20
    .a8
.ifdef FASTPATH
    lda #1
    sta MEMSEL
    .byte $5c
    .word body
    .byte $80
.endif
body:
    phk
    plb
.ifdef TIMED
    stz NMITIMEN
    stz a:$2133
    stz a:$0020
    stz a:$0021
    lda #$80
    sta a:$2100
.ifdef DISPLAY
    lda #1
    sta a:$2105
    stz a:$212c
    stz a:$212d
    stz a:$2130
    stz a:$2131
    stz a:$2121
    lda #$c2
    sta a:$2122
    lda #$38
    sta a:$2122
    lda #$0f
    sta a:$2100
    lda #$80
.endif
    sta a:$4201
    lda a:$4210
    lda #$80
    sta NMITIMEN
    ; Start away from the reset scanline. This delay precedes every mark.
.ifndef START_DELAY
START_DELAY = 620
.endif
.ifdef CALLER_STATE
    rep #$20
    .a16
    lda #$0200
    tcd
    sep #$20
    .a8
    lda #$81
    pha
    plb
.endif
    ldx #START_DELAY
phase:
    dex
    bne phase
    ldx #0
    jsr mark
.endif
.ifdef FROM_TOKEN
    rep #$20
    .a16
    stz a:RS_SAT
    sep #$20
    .a8
    .ifdef FIRST_LAYER
        .if ::FIRST_LAYER > 0
            rep #$20
            .a16
            ldx #0
@carry:
            lda a:FF_END,x
            sta a:EMB_OUT,x
            inx
            inx
            cpx #128
            bne @carry
            sep #$20
            .a8
        .else
            .ifdef SEQUENCE
                rep #$20
                .a16
.ifndef NIGHT_ENTRY
                lda a:SEQ_POS
                cmp a:SEQ_PREFIX_LEN
                bcs @generated
                asl a
                tax
.ifdef ACTION_INPUT
                lda f:$7e3900,x
.elseif .defined(TERMINAL_INPUT)
                lda a:$1f76,x
.else
                lda seq_prompt_ids,x
.endif
                sta a:SEQ_TOKEN
@generated:
.endif
.ifdef DRY_HISTORY
                lda a:SEQ_POS
                asl a
                tax
                lda a:SEQ_TOKEN
                sta f:$7e3c00,x
.endif
                sep #$20
                .a8
                ldy a:SEQ_TOKEN
            .else
                ldy #INPUT_TOKEN
            .endif
            jsr load_embedding
        .endif
    .else
        ldy #INPUT_TOKEN
        jsr load_embedding
    .endif
    rep #$20
    .a16
    lda #EMB_OUT
    sta a:N_SOURCE
    stz a:N_GAIN_OFFSET
    sep #$20
    .a8
    jsr rms64
    projection WQ_ADDR, N_INPUT, 64, $0400, WQ_BANK, 64
.elseif .defined(CALLER_STATE)
    jsr call_wq
.elseif .defined(BANKED)
    projection WQ_ADDR, xq, 64, $0400, WQ_BANK, 64
.else
    projection wq, xq, 64, $0400, 0, 64
.endif
.ifdef TIMED
    ldx #7
    jsr mark
.endif
.ifndef BOS_LAYER
.ifdef CALLER_STATE
    record_caller 0
    ldx #21
    jsr mark
    jsr call_w2
.elseif .defined(BANKED)
    projection W2_ADDR, x2, 172, $04c0, W2_BANK, 64
.else
    projection w2, x2, 172, $04c0, 0, 64
.endif
.ifdef TIMED
    ldx #14
    jsr mark
.ifdef CALLER_STATE
    record_caller 3
    ; Resume ordinary scaling and embedding checks after the timed call.
    phk
    plb
    rep #$20
    .a16
.ifdef WRAM_DP
    lda #0
.else
    lda #$2100
.endif
    tcd
    sep #$20
    .a8
.endif
.endif
.endif
.ifdef FROM_TOKEN
    projection WK_ADDR, N_INPUT, 64, $0c00, WK_BANK, 32
    projection WV_ADDR, N_INPUT, 64, $0c60, WV_BANK, 32
.endif
.ifdef SCALED
    rep #$20
    .a16
    stz a:RS_SAT
    sep #$20
    .a8
    scale_rows $0400, $0900, SQ_ADDR, SQ_BANK, Q_M, Q_E, 9, 64, 1
    .ifndef BOS_LAYER
    scale_rows $04c0, $0980, S2_ADDR, S2_BANK, F_M, F_E, 11, 64, 0
    .endif
.ifdef FROM_TOKEN
    rep #$20
    .a16
    lda a:RS_SAT
    pha
    stz a:RS_SAT
    sep #$20
    .a8
    scale_rows $0c00, $0d00, SK_ADDR, SK_BANK, Q_M, Q_E, 9, 32, 1
    scale_rows $0c60, $0d40, SV_ADDR, SV_BANK, Q_M, Q_E, 11, 32, 1
    rep #$20
    .a16
    lda a:RS_SAT
    sta a:$0d80
    pla
    sta a:RS_SAT
    sep #$20
    .a8
.ifdef SEQUENCE
    ldy a:SEQ_POS
.else
    ldy #TOKEN_POSITION
.endif
    jsr rotate_qk
    jsr pack_attention
.if ::TOKEN_POSITION = 0
    rep #$20
    .a16
    lda a:RS_SAT
    pha
    sep #$20
    .a8
.ifdef SEQUENCE
    jsr sequence_mix
.else
    jsr mix_first_position
.endif
    projection WO_ADDR, BOS_PACK, 64, BOS_RAW, WO_BANK, 64
    rep #$20
    .a16
    stz a:RS_SAT
    sep #$20
    .a8
    scale_rows BOS_RAW, BOS_WO, SO_ADDR, SO_BANK, PACK_M, PACK_E, 11, 64, 1
    rep #$20
    .a16
    lda a:RS_SAT
    sta a:BOS_CLAMPS+2
    pla
    sta a:RS_SAT
    sep #$20
    .a8
    add_residual EMB_OUT, BOS_WO, BOS_RES, BOS_CLAMPS+4
    jsr finish_bos_layer
.ifdef FIRST_LAYER
    .include "first_position.inc"
.endif
.ifdef TIMED
    ldx #14
    jsr mark
.endif
.endif
.endif
    .ifndef FROM_TOKEN
    ldy #INPUT_TOKEN
    jsr load_embedding
    .endif
.endif
.ifdef TIMED
    stz NMITIMEN
.endif
    lda #1
    sta a:$0010
done:
.ifdef TERMINAL_OUTPUT
    jml f:$0e8006
.endif
    check_edit
    bra done
.endproc

.ifdef TERMINAL_INPUT
edit_again = reset::edit_entry
.ifdef ACTION_INPUT
action_next_entry = reset::action_next
.endif
.endif
.ifdef NIGHT_ENTRY
start_night = reset::night_entry
; Supply the immutable prompt that matches the validated bank-14 KV prefix.
; A = address in bank zero, X = token count, Y = requested output count.
describe_night:
    .a16
    .i16
    lda #seq_prompt_ids
    ldx #PREFIX_LENGTH
    ldy #(SEQ_COUNT-PREFIX_LENGTH+1)
    rtl
resume_night:
.ifdef WRAM_DP
    lda #0
.else
    lda #$2100
.endif
    tcd
    sep #$20
    .a8
.ifdef FASTPATH
    jml f:$808000
.else
    jml f:$008000
.endif
abort_night:
    jml f:$0f8006
.endif
layer_body = reset::body
.ifdef SCORE_PHRASES
.include "phrase_choice.inc"
.endif
.ifdef FIRST_LAYER
    .if FIRST_LAYER = 4
.ifdef TOOL_ONLY
agent_weights: .res 5 * 64, 0
agent_scales: .res 5 * 2, 0
.endif
tool_rows: .res 10, 0
    .endif
.endif

.ifdef SEQUENCE
    .if FIRST_LAYER = 0
seq_prompt_len: .word 1
seq_prompt_ids: .res 16 * 2
    .endif
.endif
.byte "5A22LM-PROJECTIONS", 0
.ifdef BANKED
    .assert WQ_ADDR >= $8000 && WQ_ADDR + 64*64 <= $10000, error, "Wq bank crossing"
    .assert W2_ADDR >= $8000 && W2_ADDR + 64*172 <= $10000, error, "W2 bank crossing"
.else
wq: .res 64*64, 0
.ifdef WORDMAC
    .res 64*64, 0
.endif
.endif
.ifndef FROM_TOKEN
xq: .res 64, 0
.endif
.ifndef BANKED
w2: .res 64*172, 0
.ifdef WORDMAC
    .res 64*172, 0
.endif
.endif
.ifndef BOS_LAYER
x2: .res 172, 0
.endif

.segment "HEADER"
.ifdef NIGHT_ENTRY
.byte "SUPER MIDNIGHT SIGNAL"
.elseif .defined(ACTION_INPUT)
.byte "STATION ACTION DESK  "
.elseif .defined(TERMINAL_INPUT)
.byte "TOKENS4SNES TERMINAL "
.else
.byte "PROJECTION BENCH     "
.endif
.ifdef FASTPATH
.byte $30
.else
.byte $20
.endif
.ifdef NIGHT_ENTRY
.byte $02
.else
.byte $00
.endif
.ifdef BANKED
.byte $09
.else
.byte $05
.endif
.ifdef NIGHT_ENTRY
.byte $05
.else
.byte $00
.endif
.byte $01,$00,$00
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub
.ifdef TIMED
.word count_nmi
.elseif .defined(TERMINAL_INPUT) .or .defined(NIGHT_ENTRY)
.word terminal_nmi
.else
.word rti_stub
.endif
.word 0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
