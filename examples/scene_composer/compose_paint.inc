; The painting show. The solver works out of sight; this file presents
; what it found the way a television painter would: talk the plan over a
; sketch, wash the sky, lay in the distance, sweep the water and ground,
; carry the subjects in, add the small touches, then step back. Nothing
; here writes the composer state or the step log, so every hash and the
; final state are exactly the hidden solver's.
;
; The host is Wren, an original character. The show runs as a second
; thread with its own stack and direct page. The solver thread hands it a
; snapshot of the state at every step through a queue in bank $7F and
; yields to it once per field from its cell hook and its loops, so the
; painter keeps moving while the solver works. The show draws only from
; its own copy of the state (VSTATE). Narration pages are two text rows
; (22 and 23) in a ring of sixteen 192-byte pages. nar_tick types the page
; on screen one character per field and starts the next page once the
; current one has been read.

CARRY_I = $07c6               ; object travelling with the painter, or $ffff
CARRY_DX = $07c8
CARRY_DY = $07ca
P_BX = $07cc                  ; painter centre x
P_BY = $07ce                  ; painter sprite y
DET_LIM = $07d0               ; details at or right of this x stay hidden
TEXT_ATTR = $07d2             ; ORed into every character put_str writes
WK_TX = $07d4                 ; walk target
WK_TY = $07d6
SPEED = $07d8                 ; pixels per field on each axis
SW_BAND = $07da
SW_DIR = $07dc
SW_K = $07de
SW_END = $07e0
SW_N = $07e2                  ; strokes so far, for the stroke direction
NB_X = $07e4                  ; page cursor
NB_ROW = $07e6
NQ_HEAD = $07e8               ; next page to show
NQ_TAIL = $07ea               ; next free page
NAR_T0 = $07ec                ; field the page on screen finished typing
NB_SLOT = $07ee               ; page being written
NAR_CUR = $07f0               ; page on screen
NAR_CURHOLD = $07f2
NAR_K = $07f4                 ; bytes of the page on screen typed so far
NAR_MAX = $07f6
NAR_SRC = $07f8
NAR_TYPED = $07fa             ; field of the last typed character
PG_A = $07fc                  ; page that raises the plan boxes
SW_Y = $07fe

PLAN_ROLE = $e600             ; words per object
PLAN_TGT = $e610
SKYREF = $e620
PLAN_CX = $e630
PLAN_X0 = $e640
PLAN_Y0 = $e650
PLAN_WT = $e660
PLAN_HT = $e670
PS_I = $e680
PS_N = $e682
PS_K = $e684
PS_T = $e686
PS_U = $e688
PS_V = $e68a
PS_M = $e68c
PS_J = $e68e
PS_L = $e690
PS_C = $e692
SKY_OUT = $e694
SKY_L = $e696
SKY_N = $e698
SKY_C = $e69a
SKY_A = $e69c
HB = $e69e                    ; HDMA buffer toggle
NAR_LEN = $e6a0               ; 16 words
NAR_HOLD = $e6c0              ; 16 words
SW_T = $e6e0
PAGES = $e800                 ; 16 x 192 bytes
PL_LAY = $e6e2                ; layer of the show's set_layer
PL_T = $e6e4
EV_KIND = $e6e6               ; the event the show is presenting
EV_ISSUE = $e6e8
EV_ACT = $e6ea
EV_P1 = $e6ec
EV_P2 = $e6ee
EV_KEPT = $e6f0
EV_SCORE = $e6f2
CARRY_FIX = $e6f4             ; 1 while a carried object keeps its offset
IDLE_X = $e6f6                ; idle walk target
IDLE_ON = $e6fc
CW_STAGE = $e6f8              ; critic wait stage; $8000 while landing
CW_T0 = $e6fa
VSTATE = $f880                ; the show's copy of the hashed state
VG0 = VSTATE
VOBJS = VSTATE+(OBJS-STATE)
VDETS = VSTATE+(DETS-STATE)
VNOBJ = VSTATE+(NOBJ-STATE)
VNDET = VSTATE+(NDET-STATE)
VBLOCK = VSTATE+(BLOCKOUT-STATE)
VIEW_LEN = BLOCKOUT-STATE+2
OLDG = $fc00                  ; grids before the last event
OLDO = $fe80                  ; objects before the last event
SKYBUF = $f400                ; two 160-byte HDMA sky tables

CANVAS = $573a                ; primed canvas where the sky is not washed yet
HOLD = 65                     ; fields a typed page stays before the next
CRIT_HOLD = 50                ; a verdict follows a finding already read
WALK = 4                      ; walking speed, pixels per field
BRUSH = 6                     ; stroke speed
ROLE_ROOT = 0
ROLE_ON = 1
ROLE_IN = 2
ROLE_SKY = 3
ROLE_PROP = 4
BOX_TILE = 40                 ; eight outline tiles follow the digits
SIG_ROW = 18                  ; Wren signs the lower right corner
SIG_COL = 26

; ---------------------------------------------------------------- setup
.proc paint_init
    .a16
    .i16
    lda #$ffff
    sta CARRY_I
    sta NAR_CUR
    sta NAR_T0
    sta PG_A
    lda #$7fff
    sta DET_LIM
    stz TEXT_ATTR
    stz NQ_HEAD
    stz NQ_TAIL
    stz NAR_CURHOLD
    stz NAR_K
    stz NAR_MAX
    stz SW_N
    stz HB
    stz CARRY_FIX
    stz CW_STAGE
    stz a:NAR_OVF
    lda #WALK
    sta SPEED
    lda #236
    sta P_BX
    lda #132
    sta P_BY
    sep #$20
    .a8
    lda #$ec
    sta a:PAINT_T
    lda #$08
    sta a:PAINT_M
    lda #$6f                   ; palette 7, priority 2, facing the canvas
    sta a:PAINT_A
    rep #$20
    .a16
    jsr painter_put
    jmp clear_labels
.endproc

.proc clear_labels
    .a16
    .i16
    ldx #0
@loop:
    stz a:LABELS,x
    inx
    inx
    cpx #1280
    bne @loop
    rts
.endproc

; ---------------------------------------------------------------- threads
; The solver and the show each keep A, X, Y, P, DB and D on their own
; stack. to_p and to_s save one thread and resume the other where it last
; switched.
.proc to_p
    php
    rep #$30
    pha
    phx
    phy
    phb
    phd
    tsc
    sta f:S_SP
    lda f:P_SP
    tcs
    pld
    plb
    ply
    plx
    pla
    plp
    rts
.endproc

.proc to_s
    php
    rep #$30
    pha
    phx
    phy
    phb
    phd
    tsc
    sta f:P_SP
    lda f:S_SP
    tcs
    pld
    plb
    ply
    plx
    pla
    plp
    rts
.endproc

; Solver side: once per field, let the show run until it waits for the
; next field. Every register and flag survives.
.proc s_yield
    php
    rep #$20
    pha
    lda f:P_DONE
    bne @stay
    lda f:NMI_COUNT
    cmp f:P_FIELD
    beq @stay
    pla
    plp
    jmp to_p
@stay:
    pla
    plp
    rts
.endproc

; Start the show thread: its direct page starts as a copy of the
; solver's, for the kit pointers, and its stack holds a switch frame
; that resumes at p_main.
.proc p_start
    .a16
    .i16
    ldx #0
    ldy #P_DP
    lda #255
    mvn #$7e,#$7e
    stz a:EV_HEAD
    stz a:EV_TAIL
    stz a:P_DONE
    stz a:SN_ISSUE
    stz a:SN_KEPT
    lda a:NMI_COUNT
    sta a:P_FIELD
    tsc
    sta a:S_SP
    lda #P_STACK
    tcs
    pea p_main-1
    sep #$20
    .a8
    lda #$00                   ; 16-bit registers
    pha
    rep #$20
    .a16
    pea 0
    pea 0
    pea 0
    sep #$20
    .a8
    lda #$7e
    pha
    rep #$20
    .a16
    pea P_DP
    tsc
    sta a:P_SP
    lda a:S_SP
    tcs
    rts
.endproc

; Solver side: queue a snapshot of the state with event kind A and the
; step's fields for the show.
.proc snap
    .a16
    .i16
    pha
@room:
    lda a:EV_TAIL
    sec
    sbc a:EV_HEAD
    cmp #31
    bcc @ok
    jsr s_yield
    bra @room
@ok:
    lda a:EV_TAIL
    and #31
    xba
    asl a
    asl a
    sta a:SN_T
    tay
    ldx #STATE
    lda #VIEW_LEN-1
    phb
    mvn #$7e,#$7f
    plb
    ldx a:SN_T
    pla
    sta f:EV_META,x
    lda a:SN_ISSUE
    sta f:EV_META+2,x
    lda LAST_ACT
    sta f:EV_META+4,x
    lda LAST_P1
    sta f:EV_META+6,x
    lda LAST_P2
    sta f:EV_META+8,x
    lda a:SN_KEPT
    sta f:EV_META+10,x
    lda SCORE
    sta f:EV_META+12,x
    inc a:EV_TAIL
    jmp s_yield
.endproc

; ---------------------------------------------------------------- narration
; Page address of slot A.
.proc slot_addr
    .a16
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    pha
    asl a
    clc
    adc 1,s
    sta 1,s
    pla
    clc
    adc #PAGES
    rts
.endproc

; Type what the fields since the last call allow, then start the next
; page once the one on screen has been typed and held. Every register
; and flag survives, so the solver can call this per cell.
.proc nar_tick
    php
    rep #$30
    .a16
    .i16
    pha
    phx
    phy
@type:
    lda NAR_K
    cmp NAR_MAX
    bcs @typed
    lda NAR_TYPED
    cmp a:NMI_COUNT
    beq @out
    inc NAR_TYPED
@char:
    lda NAR_SRC
    clc
    adc NAR_K
    tax
    lda a:0,x
    ldx NAR_K
    sta a:ROW22,x
    inx
    inx
    stx NAR_K
    cmp #0
    bne @type                  ; one visible character per field
    cpx NAR_MAX
    bcc @char
@typed:
    lda NAR_T0
    cmp #$ffff
    bne @held
    lda a:NMI_COUNT
    sta NAR_T0
    bra @out
@held:
    lda NQ_HEAD
    cmp NQ_TAIL
    beq @out
    lda a:NMI_COUNT
    sec
    sbc NAR_T0
    cmp NAR_CURHOLD
    bcc @out
    jsr nar_start
@out:
    ply
    plx
    pla
    plp
    rts
.endproc

.proc nar_start
    .a16
    .i16
    ldx #0
@clear:
    stz a:ROW22,x
    inx
    inx
    cpx #192
    bne @clear
    lda NQ_HEAD
    sta NAR_CUR
    asl a
    tax
    lda a:NAR_HOLD,x
    sta NAR_CURHOLD
    lda a:NAR_LEN,x
    sta NAR_MAX
    lda NQ_HEAD
    jsr slot_addr
    sta NAR_SRC
    stz NAR_K
    lda a:NMI_COUNT
    sta NAR_TYPED
    lda #$ffff
    sta NAR_T0
    lda NQ_HEAD
    inc a
    and #15
    sta NQ_HEAD
    lda NAR_CUR
    cmp PG_A
    bne @done
    lda #$ffff
    sta PG_A
    jsr draw_boxes
@done:
    rts
.endproc

; One displayed field: let the solver work until the next field, then
; type narration.
.proc frame_wait
    .a16
    .i16
    lda a:NMI_COUNT
    sta a:P_FIELD
    jsr to_s
    jmp nar_tick
.endproc

; A fresh page at the tail of the ring, cursor at row 0, column 2.
.proc nar_new
    .a16
    .i16
@room:
    lda NQ_TAIL
    sec
    sbc NQ_HEAD
    and #15
    cmp #12
    bcc @ok
    jsr frame_wait
    bra @room
@ok:
    lda NQ_TAIL
    sta NB_SLOT
    jsr slot_addr
    tax
    ldy #96
@clear:
    stz a:0,x
    inx
    inx
    dey
    bne @clear
    stz NB_ROW
    jmp nar_at
.endproc

.proc nar_at
    .a16
    .i16
    lda NB_SLOT
    jsr slot_addr
    sta NB_X
    lda NB_ROW
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    clc
    adc NB_X
    adc #4
    sta NB_X
    rts
.endproc

.proc nar_row
    .a16
    .i16
    inc NB_ROW
    jmp nar_at
.endproc

; Bank 0 text at A onto the page.
.proc say
    .a16
    .i16
    ldx NB_X
    jsr put_rom
    stx NB_X
    jmp nar_check
.endproc

; Concept name for key A onto the page.
.proc say_key
    .a16
    .i16
    ldx NB_X
    jsr put_name
    stx NB_X
    jmp nar_check
.endproc

; Flag a row that runs past column 29 or a page past two rows.
; composer-check fails on the flag.
.proc nar_check
    .a16
    .i16
    lda NB_SLOT
    jsr slot_addr
    eor #$ffff
    sec
    adc NB_X                   ; offset in the page
    sta PL_T
    lda NB_ROW
    cmp #2
    bcs @over
    xba
    lsr a
    lsr a                      ; row * 64
    clc
    adc #60
    cmp PL_T
    bcs @ok
@over:
    inc a:NAR_OVF
@ok:
    rts
.endproc

; Name of object A onto the page.
.proc say_obj
    .a16
    .i16
    OBJOFF
    lda a:VOBJS+O_KEY,x
    jmp say_key
.endproc

; String A of the .addr table at Y onto the page.
.proc say_table
    .a16
    .i16
    ldx NB_X
    jsr put_table
    stx NB_X
    jmp nar_check
.endproc

.proc nar_len
    .a16
    .i16
    lda NB_SLOT
    jsr slot_addr
    eor #$ffff
    sec
    adc NB_X
    pha
    lda NB_SLOT
    asl a
    tax
    pla
    sta a:NAR_LEN,x
    rts
.endproc

; Queue the page; it stays HOLD fields once typed.
.proc nar_push
    .a16
    .i16
    lda NB_SLOT
    asl a
    tax
    lda #HOLD
    sta a:NAR_HOLD,x
    jsr nar_len
    lda NQ_TAIL
    inc a
    and #15
    sta NQ_TAIL
    rts
.endproc

; The queued page grew; if it is on screen, keep typing.
.proc nar_more
    .a16
    .i16
    jsr nar_len
    lda NB_SLOT
    cmp NAR_CUR
    bne @done
    asl a
    tax
    lda a:NAR_LEN,x
    sta NAR_MAX
    lda a:NAR_HOLD,x
    sta NAR_CURHOLD
    lda a:NMI_COUNT
    sta NAR_TYPED
    lda #$ffff
    sta NAR_T0
@done:
    rts
.endproc

; Until every page is typed and held.
.proc nar_wait
    .a16
    .i16
@loop:
    jsr nar_tick
    lda NQ_HEAD
    cmp NQ_TAIL
    bne @frame
    lda NAR_K
    cmp NAR_MAX
    bcc @frame
    lda NAR_T0
    cmp #$ffff
    beq @frame
    lda a:NMI_COUNT
    sec
    sbc NAR_T0
    cmp NAR_CURHOLD
    bcs @done
@frame:
    jsr frame_wait
    bra @loop
@done:
    rts
.endproc

; ---------------------------------------------------------------- painter
; The NMI copies PAINT_X and PAINT_Y into sprite 0 every field.
.proc painter_put
    .a16
    .i16
    sep #$20
    .a8
    lda P_BX
    sec
    sbc #8
    sta a:PAINT_X
    lda P_BY
    sta a:PAINT_Y
    rep #$20
    .a16
    rts
.endproc

; Signed distance A, capped at SPEED.
.proc toward
    .a16
    cmp #0
    beq @done
    bmi @neg
    cmp SPEED
    bcc @done
    lda SPEED
@done:
    rts
@neg:
    eor #$ffff
    inc a
    cmp SPEED
    bcc :+
    lda SPEED
:   eor #$ffff
    inc a
    rts
.endproc

; Face the direction of a signed step A.
.proc face
    .a16
    cmp #0
    beq @done
    bmi @left
    lda #$2f
    bra @set
@left:
    lda #$6f
@set:
    sep #$20
    .a8
    sta a:PAINT_A
    rep #$20
    .a16
@done:
    rts
.endproc

; One step of the brush toward SW_END.
.proc stroke_step
    .a16
    .i16
    lda SW_END
    sec
    sbc P_BX
    jsr toward
    pha
    jsr face
    pla
    clc
    adc P_BX
    sta P_BX
    jmp painter_put
.endproc

; Walk to (WK_TX, WK_TY) at SPEED, carrying CARRY_I if set.
.proc walk_to
    .a16
    .i16
@loop:
    lda P_BX
    cmp WK_TX
    bne @step
    lda P_BY
    cmp WK_TY
    beq @done
@step:
    lda WK_TX
    sec
    sbc P_BX
    jsr toward
    pha
    jsr face
    pla
    clc
    adc P_BX
    sta P_BX
    lda WK_TY
    sec
    sbc P_BY
    jsr toward
    clc
    adc P_BY
    sta P_BY
    jsr painter_put
    jsr carry_update
    jsr frame_wait
    bra @loop
@done:
    rts
.endproc

.proc carry_update
    .a16
    .i16
    lda CARRY_I
    cmp #$ffff
    beq @done
    lda CARRY_FIX
    bne @draw
    lda P_BX
    sec
    sbc WK_TX
    sta CARRY_DX
    lda P_BY
    sec
    sbc WK_TY
    sta CARRY_DY
@draw:
    jmp render_oam
@done:
    rts
.endproc

; Walk to the right edge and look back at the canvas.
.proc step_back
    .a16
    .i16
    lda #WALK
    sta SPEED
    lda #240
    sta WK_TX
    lda #136
    sta WK_TY
    jsr walk_to
    lda #$ffff
    jmp face
.endproc

; Start and end of the next stroke; strokes alternate direction.
.proc stroke_ends
    .a16
    .i16
    lda SW_N
    and #1
    sta SW_DIR
    beq @ltr
    lda #248
    sta WK_TX
    lda #8
    sta SW_END
    rts
@ltr:
    lda #8
    sta WK_TX
    lda #248
    sta SW_END
    rts
.endproc

; ---------------------------------------------------------------- sky wash
; Build the HDMA sky into the spare buffer with lines from A down on the
; bare canvas. sky_commit points channel 7 at it.
.proc sky_build
    .a16
    .i16
    sta SW_T
    lda TIME
    and #$00ff
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    sta PZ
    asl a
    clc
    adc PZ                     ; time * 192
    clc
    adc #128
    adc P_PAL
    sta PZ
    lda P_PAL+2
    sta PZ+2
    lda HB
    eor #1
    sta HB
    beq :+
    lda #SKYBUF+160
    bra :++
:   lda #SKYBUF
:   sta SKY_OUT
    tax
    ldy #0
    stz SKY_L
@entry:
    lda [PZ],y
    and #$00ff
    beq @end
    sta SKY_N
    iny
    iny
    iny
    lda [PZ],y
    sta SKY_C
    iny
    iny
    lda SKY_L
    cmp #160
    bcs @whole
    lda SW_T
    sec
    sbc SKY_L
    bcs :+
    lda #0
:   cmp SKY_N
    bcc :+
    lda SKY_N
:   sta SKY_A
    cmp #0
    beq @canvas
    lda SKY_C
    jsr sky_emit
@canvas:
    lda SKY_N
    sec
    sbc SKY_A
    beq @step
    sta SKY_A
    lda #CANVAS
    jsr sky_emit
    bra @step
@whole:
    lda SKY_N
    sta SKY_A
    lda SKY_C
    jsr sky_emit
@step:
    lda SKY_L
    clc
    adc SKY_N
    sta SKY_L
    bra @entry
@end:
    stz a:0,x
    rts
.endproc

; SKY_A lines of colour A at X.
.proc sky_emit
    .a16
    .i16
    sta a:3,x
    lda SKY_A
    and #$00ff
    sta a:0,x
    stz a:1,x
    txa
    clc
    adc #5
    tax
    rts
.endproc

; The NMI writes SKY_PTR to the channel 7 table address every field, so
; the new table starts with the next frame. One build per field keeps the
; table being written off the screen.
.proc sky_commit
    .a16
    .i16
    lda SKY_OUT
    sta a:SKY_PTR
    rts
.endproc

; The sky from line A down as bare canvas, from the next field.
.proc sky_now
    .a16
    .i16
    jsr sky_build
    jsr sky_commit
    jmp frame_wait
.endproc

; Two broad passes over the sky band, top to bottom, full width.
.proc sky_wash
    .a16
    .i16
    stz SW_BAND
@pass:
    lda #WALK
    sta SPEED
    jsr stroke_ends
    lda SW_BAND
    ldx #80
    jsr mul16
    sta SW_Y                   ; top line of the pass
    clc
    adc #10
    sta WK_TY
    jsr walk_to
    lda #BRUSH
    sta SPEED
@sweep:
    jsr stroke_step
    ; washed down to top + progress * 80 / 240
    lda P_BX
    sec
    sbc #8
    ldx SW_DIR
    beq :+
    eor #$ffff
    sec
    adc #240
:   ldx #80
    jsr mul16
    ldx #240
    jsr div16
    clc
    adc SW_Y
    cmp #160
    bcc :+
    lda #160
:   jsr sky_build
    jsr sky_commit
    jsr frame_wait
    lda P_BX
    cmp SW_END
    bne @sweep
    inc SW_N
    inc SW_BAND
    lda SW_BAND
    cmp #2
    bne @pass
    lda #160
    jsr sky_now
    lda #WALK
    sta SPEED
    rts
.endproc

; ---------------------------------------------------------------- layer strokes
; Reveal layer A in horizontal strokes, one 32-pixel band per stroke,
; skipping bands the solver left as they are. Each column of the band is
; painted as the brush passes its centre.
.proc reveal_layer
    .a16
    .i16
    jsr p_set_layer
    stz SW_BAND
@band:
    jsr band_dirty
    bcs :+
    jmp @next
:   lda #WALK
    sta SPEED
    jsr stroke_ends
    lda SW_BAND
    asl a
    asl a
    asl a
    asl a
    asl a
    clc
    adc #8
    sta WK_TY
    jsr walk_to
    lda #BRUSH
    sta SPEED
    stz SW_K
@sweep:
    jsr stroke_step
@reveal:
    lda SW_K
    cmp #16
    bcs @frame
    ldx SW_DIR
    beq :+
    eor #15
:   sta SW_Y
    asl a
    asl a
    asl a
    asl a
    clc
    adc #8
    ldx SW_DIR
    bne @rtl
    cmp P_BX
    beq @paint
    bcs @frame
    bra @paint
@rtl:
    cmp P_BX
    bcc @frame
@paint:
    jsr paint_col
    inc SW_K
    bra @reveal
@frame:
    jsr frame_wait
    lda P_BX
    cmp SW_END
    bne @sweep
    inc SW_N
@next:
    inc SW_BAND
    lda SW_BAND
    cmp #5
    beq :+
    jmp @band
:   lda #WALK
    sta SPEED
    rts
.endproc

; Grid value of cell A in the show's copy of the current layer.
.proc pgrid_at
    .a16
    .i16
    asl a
    clc
    adc GOFF
    tay
    lda a:VG0,y
    rts
.endproc

; set_layer for the show: its own pointers, from its copy of the state.
.proc p_set_layer
    .a16
    .i16
    sta PL_LAY
    asl a
    asl a
    tax
    lda P_META0,x
    sta PM
    lda P_META0+2,x
    sta PM+2
    lda VBLOCK
    and #$00ff
    ldx #3200
    jsr mul16
    sta T0
    lda PL_LAY
    beq :+
    lda #1600
:   clc
    adc T0
    adc P_BLOCK
    sta PT
    lda P_BLOCK+2
    sta PT+2
    stz GOFF
    lda #BG2SH
    sta SHBASE
    lda PL_LAY
    beq :+
    lda #320
    sta GOFF
    lda #BG1SH
    sta SHBASE
:   rts
.endproc

; Both cells of column SW_Y in band SW_BAND.
.proc paint_col
    .a16
    .i16
    lda SW_BAND
    asl a
    asl a
    asl a
    asl a
    asl a
    clc
    adc SW_Y
    sta SW_T
    jsr pgrid_at
    ldx SW_T
    jsr put_cell
    lda SW_T
    clc
    adc #16
    sta SW_T
    jsr pgrid_at
    ldx SW_T
    jmp put_cell
.endproc

; Carry set when some cell of band SW_BAND differs from its shadow.
.proc band_dirty
    .a16
    .i16
    lda SW_BAND
    asl a
    asl a
    asl a
    asl a
    asl a
    sta SW_T
    clc
    adc #32
    sta SW_K
@cell:
    lda SW_T
    jsr cell_dirty
    bcs @yes
    inc SW_T
    lda SW_T
    cmp SW_K
    bne @cell
    clc
@yes:
    rts
.endproc

.proc cell_dirty
    .a16
    .i16
    sta T3
    jsr pgrid_at
    sta T0
    lda CW_STAGE
    cmp #$8000
    bne @shadow
    lda T0                     ; landing a revision: compare with the grid before it
    cmp a:OLDG,y
    beq :+
    sec
    rts
:   clc
    rts
@shadow:
    lda T3
    and #$00f0
    asl a
    asl a
    asl a
    sta T1
    lda T3
    and #15
    asl a
    asl a
    clc
    adc T1
    adc SHBASE
    tax
    lda T0
    cmp #NONE
    bne @meta
    lda a:0,x
    ora a:2,x
    ora a:64,x
    ora a:66,x
    bne @diff
    clc
    rts
@meta:
    asl a
    asl a
    asl a
    asl a
    asl a
    tay
    lda [PM],y
    cmp a:0,x
    bne @diff
    iny
    iny
    lda [PM],y
    cmp a:2,x
    bne @diff
    iny
    iny
    lda [PM],y
    cmp a:64,x
    bne @diff
    iny
    iny
    lda [PM],y
    cmp a:66,x
    bne @diff
    clc
    rts
@diff:
    sec
    rts
.endproc

; ---------------------------------------------------------------- plan slots
gmat: .byte M_LAND, M_WATER, M_FLOOR, 0, M_WALL

; Role, target, centre and outline box of every object, from the plan.
; Roots share the width on thirds, sky objects go high, objects on or in
; another sit on or inside its box.
.proc plan_layout
    .a16
    .i16
    jsr sample_layers
    lda VNOBJ
    and #$00ff
    sta PS_N
    stz PS_I
@role:
    lda PS_I
    cmp PS_N
    bcc :+
    jmp @rels
:   asl a
    tay
    lda PS_I
    OBJOFF
    lda #$ffff
    sta a:PLAN_TGT,y
    sta a:SKYREF,y
    lda a:VOBJS+O_W,x
    jsr tiles_of
    sta a:PLAN_WT,y
    lda a:VOBJS+O_H,x
    jsr tiles_of
    cmp #17
    bcc :+
    lda #16
:   sta a:PLAN_HT,y
    lda a:VOBJS+O_FLAGS,x
    and #F_PROP
    beq :+
    lda #ROLE_PROP
    bra @set
:   lda a:VOBJS+O_GROUND,x
    and #$00ff
    cmp #G_SKY
    bne :+
    lda #ROLE_SKY
    bra @set
:   lda #ROLE_ROOT
@set:
    sta a:PLAN_ROLE,y
    inc PS_I
    jmp @role
@rels:
    ldx #0
    stz PS_K
@rel:
    lda PS_K
    cmp NRELS
    bcc :+
    jmp @roots
:   lda a:RELS,x
    and #$00ff
    asl a
    sta PS_T                   ; 2a
    lda a:RELS+2,x
    and #$00ff
    asl a
    sta PS_U                   ; 2b
    lda a:RELS+1,x
    and #$00ff
    sta PS_V
    cmp #R_UNDER
    bne @onin
    ldy PS_U
    lda a:PLAN_ROLE,y
    cmp #ROLE_SKY
    bne @relnext
    lda PS_T
    lsr a
    sta a:SKYREF,y
    bra @relnext
@onin:
    cmp #R_ON
    beq :+
    cmp #R_IN
    bne @relnext
:   ldy PS_T
    lda a:PLAN_ROLE,y
    bne @relnext
    ldy PS_U
    lda a:PLAN_ROLE,y
    bne @relnext
    ldy PS_T
    lda PS_U
    lsr a
    sta a:PLAN_TGT,y
    lda PS_V
    cmp #R_ON
    beq :+
    lda #ROLE_IN
    bra :++
:   lda #ROLE_ON
:   sta a:PLAN_ROLE,y
@relnext:
    inx
    inx
    inx
    inx
    inc PS_K
    jmp @rel
@roots:
    ; Like the placer: the star first at the centre, then the other roots
    ; beside it, right then left.
    lda #128
    sta PS_C                   ; right edge so far
    sta PS_J                   ; left edge so far
    stz PS_K
    lda PRIMARY
    asl a
    tay
    lda a:PLAN_ROLE,y
    bne :+
    lda PRIMARY
    sta PS_I
    jsr root_spot
:   stz PS_I
@root:
    lda PS_I
    cmp PS_N
    bcs @sky
    cmp PRIMARY
    beq @nextroot
    asl a
    tay
    lda a:PLAN_ROLE,y
    bne @nextroot
    jsr root_spot
@nextroot:
    inc PS_I
    bra @root
@sky:
    stz PS_I
@skyobj:
    lda PS_I
    cmp PS_N
    bcs @deps
    asl a
    tay
    lda a:PLAN_ROLE,y
    cmp #ROLE_SKY
    bne @nextsky
    lda #192
    ldx a:SKYREF,y
    cpx #$ffff
    beq :+
    phy
    txa
    asl a
    tay
    lda a:PLAN_CX,y
    ply
:   sta a:PLAN_CX,y
    jsr box_x
    lda #1
    sta a:PLAN_Y0,y
@nextsky:
    inc PS_I
    bra @skyobj
@deps:
    stz PS_I
@dep:
    lda PS_I
    cmp PS_N
    bcc :+
    rts
:   asl a
    tay
    lda a:PLAN_ROLE,y
    cmp #ROLE_ON
    beq :+
    cmp #ROLE_IN
    beq :+
    jmp @nextdep
:   ; m dependents of the same target, j of them before this one
    stz PS_M
    stz PS_J
    stz PS_K
@peer:
    lda PS_K
    cmp PS_N
    bcs @spot
    asl a
    tax
    lda a:PLAN_TGT,x
    cmp a:PLAN_TGT,y
    bne @nextpeer
    inc PS_M
    lda PS_K
    cmp PS_I
    bcs @nextpeer
    inc PS_J
@nextpeer:
    inc PS_K
    bra @peer
@spot:
    lda a:PLAN_TGT,y
    asl a
    tax
    stx PS_C                   ; 2t
    lda a:PLAN_WT,x
    asl a
    asl a
    asl a
    sta PS_T                   ; target width in pixels
    lda PS_J
    inc a
    tax
    lda PS_T
    jsr mul16
    ldx PS_M
    inx
    jsr div16
    sta PS_T
    ldx PS_C
    lda a:PLAN_X0,x
    asl a
    asl a
    asl a
    clc
    adc PS_T
    sta a:PLAN_CX,y
    jsr box_x
    ldx PS_C
    lda a:PLAN_ROLE,y
    cmp #ROLE_ON
    bne @inside
    lda a:PLAN_Y0,x
    dec a
    jsr box_y
    bra @nextdep
@inside:
    lda a:PLAN_Y0,x
    clc
    adc a:PLAN_HT,x
    sec
    sbc #2
    jsr box_y
    ldx PS_C
    lda a:PLAN_Y0,x
    inc a
    cmp a:PLAN_Y0,y
    bcc @nextdep
    sta a:PLAN_Y0,y
@nextdep:
    inc PS_I
    jmp @dep
.endproc

; Planned box of root PS_I (Y = 2 * PS_I), the PS_K-th root.
.proc root_spot
    .a16
    .i16
    lda a:PLAN_WT,y
    asl a
    asl a
    sta PS_T                   ; half width in pixels
    lda PS_K
    bne @side
    lda #128
    bra @cx
@side:
    and #1
    beq @left
    lda PS_C
    clc
    adc PS_T
    bra @cx
@left:
    lda PS_J
    sec
    sbc PS_T
@cx:
    sta a:PLAN_CX,y
    clc
    adc PS_T
    cmp PS_C
    bcc :+
    sta PS_C
:   lda a:PLAN_CX,y
    sec
    sbc PS_T
    cmp PS_J
    bcs :+
    sta PS_J
:   inc PS_K
    jsr box_x
    lda PS_I
    jsr ground_row
    jmp box_y
.endproc

; Pixels A to whole tiles, at least two.
.proc tiles_of
    .a16
    and #$00ff
    clc
    adc #7
    lsr a
    lsr a
    lsr a
    cmp #2
    bcs :+
    lda #2
:   rts
.endproc

; Left tile of the box of object Y / 2 from its centre, kept on screen.
.proc box_x
    .a16
    .i16
    lda a:PLAN_WT,y
    lsr a
    sta PS_T
    lda a:PLAN_CX,y
    lsr a
    lsr a
    lsr a
    sec
    sbc PS_T
    bpl :+
    lda #0
:   sta PS_T
    lda #32
    sec
    sbc a:PLAN_WT,y
    cmp PS_T
    bcs :+
    sta PS_T
:   lda PS_T
    sta a:PLAN_X0,y
    rts
.endproc

; Top tile of the box of object Y / 2 whose bottom row is A.
.proc box_y
    .a16
    .i16
    sec
    sbc a:PLAN_HT,y
    inc a
    bpl :+
    lda #0
:   sta a:PLAN_Y0,y
    rts
.endproc

; Bottom tile row for object A (Y = 2A): the top of its ground in the
; near layer's blockout under its centre.
.proc ground_row
    .a16
    .i16
    phy
    OBJOFF
    lda a:VOBJS+O_GROUND,x
    and #$00ff
    tax
    lda f:gmat,x
    and #$00ff
    sta PS_V
    lda a:PLAN_CX,y
    lsr a
    lsr a
    lsr a
    lsr a
    cmp #16
    bcc :+
    lda #15
:   sta PS_U
    stz PS_L
@scan:
    lda PS_L
    asl a
    asl a
    asl a
    asl a
    clc
    adc PS_U
    jsr near_sample
    cmp PS_V
    beq @found
    inc PS_L
    lda PS_L
    cmp #10
    bne @scan
    ply
    lda #15
    rts
@found:
    ply
    lda PS_L
    asl a
    inc a
    ldx PS_V
    cpx #M_WALL
    bne :+
    clc
    adc a:PLAN_HT,y
    dec a
:   rts
.endproc

; Layer 1 targets in PT, layer 0 targets in PX.
.proc sample_layers
    .a16
    .i16
    lda #1
    jsr p_set_layer
    lda PT
    sec
    sbc #1600
    sta PX
    lda PT+2
    sta PX+2
    rts
.endproc

; Top-left target material of cell A: the near layer's, or the far
; layer's where the near layer is empty. Needs sample_layers.
.proc near_sample
    .a16
    .i16
    asl a
    asl a
    asl a
    clc
    adc #160
    tay
    lda [PT],y
    and #15
    bne @done
    lda [PX],y
    and #15
@done:
    rts
.endproc

; ---------------------------------------------------------------- sketch notes
; Zone names in BG3 over the blockout sketch.
.proc draw_labels
    .a16
    .i16
    lda #$2400                 ; pencil, in front
    sta TEXT_ATTR
    jsr sample_layers
    lda #0
    jsr near_sample
    bne @mats
    lda #1
    jsr near_sample
    bne @mats
    ldx #LABELS+(32+2)*2
    lda #msg_l_sky
    jsr put_rom
@mats:
    lda #M_WATER
    ldx #msg_l_water
    jsr label_up
    lda #M_LAND
    ldx #msg_l_land
    jsr label_up
    lda #M_FLOOR
    ldx #msg_l_floor
    jsr label_up
    lda #M_WALL
    ldx #msg_l_wall
    jsr label_up
    stz TEXT_ATTR
    rts
.endproc

; The highest run of three cells of material A gets the label at X.
.proc label_up
    .a16
    .i16
    sta PS_V
    stx PS_C
    stz PS_L
@row:
    jsr label_row
    bcs @done
    inc PS_L
    lda PS_L
    cmp #10
    bne @row
@done:
    rts
.endproc

.proc label_row
    .a16
    .i16
    lda #1
    sta PS_U
@col:
    lda PS_L
    asl a
    asl a
    asl a
    asl a
    clc
    adc PS_U
    sta PS_T
    jsr near_sample
    cmp PS_V
    bne @next
    lda PS_T
    inc a
    jsr near_sample
    cmp PS_V
    bne @next
    lda PS_T
    inc a
    inc a
    jsr near_sample
    cmp PS_V
    bne @next
    lda PS_L
    asl a
    inc a
    asl a
    asl a
    asl a
    asl a
    asl a
    sta PS_T
    lda PS_U
    asl a
    inc a
    clc
    adc PS_T
    asl a
    clc
    adc #LABELS
    tax
    lda PS_C
    jsr put_rom
    sec
    rts
@next:
    inc PS_U
    lda PS_U
    cmp #13
    bne @col
    clc
    rts
.endproc

; Outline boxes and names for every subject.
.proc draw_boxes
    .a16
    .i16
    lda #$2400
    sta TEXT_ATTR
    lda VNOBJ
    and #$00ff
    sta PS_N
    stz PS_I
@obj:
    lda PS_I
    cmp PS_N
    bcs @done
    asl a
    tay
    lda a:PLAN_ROLE,y
    cmp #ROLE_PROP
    beq @next
    jsr draw_box
    lda PS_I
    asl a
    tay
    jsr draw_name
@next:
    inc PS_I
    bra @obj
@done:
    stz TEXT_ATTR
    rts
.endproc

box_tiles: .byte BOX_TILE, BOX_TILE+1, BOX_TILE+2, BOX_TILE+3, 0, BOX_TILE+4, BOX_TILE+5, BOX_TILE+6, BOX_TILE+7

.proc draw_box
    .a16
    .i16
    lda a:PLAN_Y0,y
    sta PS_K                   ; top
    sta PS_L                   ; row
    clc
    adc a:PLAN_HT,y
    dec a
    cmp #20
    bcc :+
    lda #19
:   sta PS_M                   ; bottom
    lda a:PLAN_X0,y
    sta PS_T                   ; left
    clc
    adc a:PLAN_WT,y
    dec a
    sta PS_J                   ; right
@row:
    lda PS_T
    sta PS_U
@col:
    ldx #0
    lda PS_L
    cmp PS_K
    beq @rowclass
    ldx #6
    cmp PS_M
    beq @rowclass
    ldx #3
@rowclass:
    stx PS_V
    lda PS_U
    ldx #0
    cmp PS_T
    beq @colclass
    ldx #2
    cmp PS_J
    beq @colclass
    ldx #1
@colclass:
    txa
    clc
    adc PS_V
    tax
    lda f:box_tiles,x
    and #$00ff
    beq @skip
    ora #$2400
    pha
    lda PS_L
    asl a
    asl a
    asl a
    asl a
    asl a
    clc
    adc PS_U
    asl a
    tax
    pla
    sta a:LABELS,x
@skip:
    inc PS_U
    lda PS_J
    cmp PS_U
    bcs @col
    inc PS_L
    lda PS_M
    cmp PS_L
    bcs @row
    rts
.endproc

; Name of object Y / 2 inside its box when it fits, else just above.
.proc draw_name
    .a16
    .i16
    lda PS_I
    OBJOFF
    lda a:VOBJS+O_KEY,x
    and #$00ff
    sta PS_V
    jsr name_len
    sta PS_C
    lda a:PLAN_WT,y
    dec a
    dec a
    cmp PS_C
    bcc @above
    lda a:PLAN_HT,y
    cmp #3
    bcc @above
    lda a:PLAN_Y0,y
    inc a
    sta PS_L
    lda a:PLAN_X0,y
    inc a
    sta PS_U
    bra @put
@above:
    lda a:PLAN_Y0,y
    beq @below
    dec a
    sta PS_L
    bra @x
@below:
    lda a:PLAN_HT,y
    sta PS_L
@x:
    lda PS_C
    lsr a
    sta PS_U
    lda a:PLAN_CX,y
    lsr a
    lsr a
    lsr a
    sec
    sbc PS_U
    bpl :+
    lda #0
:   sta PS_U
    lda #32
    sec
    sbc PS_C
    cmp PS_U
    bcs @put
    sta PS_U
@put:
    lda PS_L
    asl a
    asl a
    asl a
    asl a
    asl a
    clc
    adc PS_U
    asl a
    clc
    adc #LABELS
    tax
    lda PS_V
    jmp put_name
.endproc

; Length of concept name A.
.proc name_len
    .a16
    .i16
    phy
    and #$00ff
    asl a
    tax
    lda f:name_text,x
    tax
    ldy #0
@loop:
    lda f:$000000,x
    and #$00ff
    beq @done
    inx
    iny
    bra @loop
@done:
    tya
    ply
    rts
.endproc

; 0 left third, 1 middle, 2 right third, from the planned centre of
; object A.
.proc side_of
    .a16
    .i16
    asl a
    tax
    lda a:PLAN_CX,x
    cmp #100
    bcs :+
    lda #0
    rts
:   cmp #157
    bcs :+
    lda #1
    rts
:   lda #2
    rts
.endproc

; ---------------------------------------------------------------- the show
; Talk the concept over the sketch. The pages type while the solver
; fills both layers out of sight.
.proc talk_plan
    .a16
    .i16
    lda #0
    jsr sky_now                ; bare canvas behind the sketch
    jsr plan_layout
    jsr show_blockout
    jsr draw_labels
    lda #1
    sta IDLE_ON
    ; tonight's subject
    jsr nar_new
    lda TIME
    and #$00ff
    ldy #open_words
    jsr say_table
    jsr nar_row
    lda PRIMARY
    jsr say_obj
    lda #msg_dot
    jsr say
    jsr nar_push
    ; the light
    jsr light_slot
    pha
    jsr nar_new
    lda 1,s
    ldy #light_a
    jsr say_table
    jsr nar_row
    pla
    ldy #light_b
    jsr say_table
    jsr nar_push
    ; where the eye lands; the plan boxes go up with this page
    jsr nar_new
    lda NB_SLOT
    sta PG_A
    lda #msg_eye
    jsr say
    jsr nar_row
    lda PRIMARY
    jsr say_obj
    lda #msg_support
    jsr say
    jsr nar_push
    ; one more subject
    lda VNOBJ
    and #$00ff
    sta PS_N
    stz PS_K
    stz PS_I
@more:
    lda PS_I
    cmp PS_N
    bcs @done
    cmp PRIMARY
    beq @next
    asl a
    tay
    lda a:PLAN_ROLE,y
    cmp #ROLE_PROP
    beq @next
    lda PS_K
    bne @done
    inc PS_K
    jsr plan_line
@next:
    inc PS_I
    bra @more
@done:
    rts
.endproc

; 0 to 2 by time of day; 3 a room, 4 a gallery.
.proc light_slot
    .a16
    .i16
    lda KIT
    cmp #KIT_INTERIOR
    beq :+
    lda TIME
    and #$00ff
    rts
:   lda GALLERY
    beq :+
    lda #4
    rts
:   lda #3
    rts
.endproc

; Plan line for object PS_I.
.proc plan_line
    .a16
    .i16
    jsr nar_new
    lda #msg_the
    jsr say
    lda PS_I
    jsr say_obj
    lda PS_I
    asl a
    tay
    lda a:PLAN_ROLE,y
    cmp #ROLE_ON
    bne :+
    lda #msg_sits_on
    bra @target
:   cmp #ROLE_IN
    bne :+
    lda #msg_goes_in
    bra @target
:   cmp #ROLE_SKY
    bne @root
    lda #msg_sits_high
    jsr say
    jsr nar_row
    lda #msg_quiet
    jsr say
    jmp nar_push
@root:
    lda #msg_keeps
    jsr say
    jsr nar_row
    lda #msg_company
    jsr say
    jmp nar_push
@target:
    jsr say
    jsr nar_row
    lda PS_I
    asl a
    tay
    lda a:PLAN_TGT,y
    jsr say_obj
    lda #msg_dot
    jsr say
    jmp nar_push
.endproc

; A page of two ROM lines, tables X and Y, entry A.
.proc say_two
    .a16
    .i16
    pha
    phx
    phy
    jsr nar_new
    lda 3,s
    tay
    lda 5,s
    jsr say_table
    jsr nar_row
    ply
    plx
    pla
    jsr say_table
    jmp nar_push
.endproc

; Paint the picture the solver found, big to small.
.proc paint_show
    .a16
    .i16
    jsr nar_wait
    stz IDLE_ON
    jsr clear_labels           ; the notes come off as the paint goes on
    ldx #BG1SH
    jsr clear_map
    lda KIT
    cmp #KIT_INTERIOR
    beq @room
    lda #0
    ldx #wash_a
    ldy #wash_b
    jsr say_two
    jsr sky_wash
    bra @far
@room:
    lda #160
    jsr sky_now
@far:
    jsr nar_wait
    lda KIT
    ldx #far_a
    ldy #far_b
    jsr say_two
    lda #0
    jsr reveal_layer
    jsr nar_wait
    lda KIT
    ldx #near_a
    ldy #near_b
    jsr say_two
    lda #1
    jsr reveal_layer
    jmp nar_wait
.endproc

; Carry every subject in, one at a time, each with its reason.
.proc place_show
    .a16
    .i16
    stz SHOW_OBJ
    lda VNOBJ
    and #$00ff
    sta PS_N
    stz PS_I
@obj:
    lda PS_I
    cmp PS_N
    bcc :+
    jmp @done
:   jsr place_line
    ; carry it from where the painter stands and set it down
    lda PS_I
    OBJOFF
    lda a:VOBJS+O_H,x
    and #$00ff
    clc
    adc a:VOBJS+O_Y,x
    sec
    sbc #16
    jsr clamp_y
    sta WK_TY
    lda a:VOBJS+O_W,x
    and #$00ff
    lsr a
    clc
    adc a:VOBJS+O_X,x
    jsr clamp_x
    sta WK_TX
    lda a:VOBJS+O_FLAGS,x
    and #F_TILES
    bne @walk                  ; tile props appear when set down
    lda PS_I
    sta CARRY_I
    inc a
    sta SHOW_OBJ
    jsr carry_update
@walk:
    jsr walk_to
    lda #$ffff
    sta CARRY_I
    lda PS_I
    inc a
    sta SHOW_OBJ
    jsr render_scene
    jsr nar_wait
    inc PS_I
    jmp @obj
@done:
    lda #$00ff
    sta SHOW_OBJ
    rts
.endproc

.proc clamp_x
    .a16
    cmp #$8000
    bcs @low
    cmp #8
    bcc @low
    cmp #240
    bcc @done
    lda #239
@done:
    rts
@low:
    lda #8
    rts
.endproc

.proc clamp_y
    .a16
    cmp #$8000
    bcs @low
    cmp #137
    bcc @done
    lda #136
@done:
    rts
@low:
    lda #0
    rts
.endproc

; 0 left third, 1 middle, 2 right third, for pixel x A.
.proc third_of
    .a16
    cmp #$8000
    bcs @left
    cmp #100
    bcc @left
    cmp #157
    bcs @right
    lda #1
    rts
@left:
    lda #0
    rts
@right:
    lda #2
    rts
.endproc

; Third of the placed object PS_I.
.proc placed_third
    .a16
    .i16
    lda PS_I
    OBJOFF
    lda a:VOBJS+O_W,x
    and #$00ff
    lsr a
    clc
    adc a:VOBJS+O_X,x
    jmp third_of
.endproc

; Why object PS_I goes where it goes.
.proc place_line
    .a16
    .i16
    jsr nar_new
    lda PS_I
    cmp PRIMARY
    bne @role
    lda #msg_in_goes
    jsr say
    lda PS_I
    jsr say_obj
    lda #msg_on_the
    jsr say
    jsr nar_row
    jsr placed_third
    ldy #third_words
    jsr say_table
    lda #msg_star
    jsr say
    jmp nar_push
@role:
    asl a
    tay
    lda a:PLAN_ROLE,y
    cmp #ROLE_PROP
    bne :+
    lda #msg_a
    jsr say
    lda PS_I
    jsr say_obj
    lda #msg_sets
    jsr say
    jmp nar_push
:   cmp #ROLE_SKY
    bne :+
    lda #msg_the
    jsr say
    lda PS_I
    jsr say_obj
    lda #msg_up_high
    jsr say
    jsr nar_row
    lda #msg_lights
    jsr say
    jmp nar_push
:   cmp #ROLE_ROOT
    bne @dep
    lda #msg_the
    jsr say
    lda PS_I
    jsr say_obj
    lda #msg_goes_on
    jsr say
    jsr nar_row
    jsr placed_third
    ldy #side_words
    jsr say_table
    lda #msg_to_balance
    jsr say
    jmp nar_push
@dep:
    pha
    lda #msg_the
    jsr say
    lda PS_I
    jsr say_obj
    pla
    cmp #ROLE_ON
    bne :+
    lda #msg_sits_on
    bra :++
:   lda #msg_goes_in
:   jsr say
    jsr nar_row
    lda PS_I
    asl a
    tay
    lda a:PLAN_TGT,y
    jsr say_obj
    lda #msg_dot
    jsr say
    jmp nar_push
.endproc

; The small touches: details appear as the brush passes them.
.proc touch_show
    .a16
    .i16
    lda VNDET
    and #$00ff
    bne :+
    rts
:   sta PS_N
    lda TIME
    and #$00ff
    beq :+
    lda #1
:   ldx #touch_a
    ldy #touch_b
    jsr say_two
    ; the brush works along the details' mean height
    stz PS_T
    ldx #0
    ldy PS_N
@sum:
    lda a:VDETS+D_Y,x
    clc
    adc PS_T
    sta PS_T
    txa
    clc
    adc #8
    tax
    dey
    bne @sum
    lda PS_T
    ldx PS_N
    jsr div16
    sec
    sbc #8
    jsr clamp_y
    sta WK_TY
    lda #$8000
    sta DET_LIM
    jsr render_oam
    lda #8
    sta WK_TX
    jsr walk_to
    lda #248
    sta SW_END
    lda #BRUSH
    sta SPEED
@sweep:
    jsr stroke_step
    lda P_BX
    sta DET_LIM
    jsr render_oam
    jsr frame_wait
    lda P_BX
    cmp SW_END
    bne @sweep
    lda #$7fff
    sta DET_LIM
    jsr render_oam
    lda #WALK
    sta SPEED
    jmp nar_wait
.endproc

; ---------------------------------------------------------------- events
EV_PLAN = 1
EV_NEAR = 2
EV_PLACE = 3
EV_SCATTER = 4
EV_FIND = 5
EV_VERDICT = 6
EV_FINAL = 7

; Next event from the solver: waits for it, keeps the grids and objects
; on screen in OLDG and OLDO, then loads the snapshot into VSTATE and its
; fields into EV_*. Returns the kind in A.
.proc wait_event
    .a16
    .i16
@wait:
    lda a:EV_HEAD
    cmp a:EV_TAIL
    bne @ready
    jsr idle_step
    jsr frame_wait
    bra @wait
@ready:
    ldx #VSTATE
    ldy #OLDG
    lda #640-1
    mvn #$7e,#$7e
    ldx #VOBJS
    ldy #OLDO
    lda #128-1
    mvn #$7e,#$7e
    lda a:EV_HEAD
    and #31
    xba
    asl a
    asl a
    pha
    tax
    ldy #VSTATE
    lda #VIEW_LEN-1
    mvn #$7f,#$7e              ; DB ends on $7E
    plx
    lda f:EV_META,x
    sta EV_KIND
    lda f:EV_META+2,x
    sta EV_ISSUE
    lda f:EV_META+4,x
    sta EV_ACT
    lda f:EV_META+6,x
    sta EV_P1
    lda f:EV_META+8,x
    sta EV_P2
    lda f:EV_META+10,x
    sta EV_KEPT
    lda f:EV_META+12,x
    sta EV_SCORE
    inc a:EV_HEAD
    lda EV_KIND
    rts
.endproc

; Wait for event kind A, skipping the ones the show does not present.
.proc wait_for
    .a16
    .i16
    sta PL_T
@next:
    jsr wait_event
    cmp PL_T
    bne @next
    rts
.endproc

; While IDLE_ON, the painter strolls along its row between the thirds.
.proc idle_step
    .a16
    .i16
    lda IDLE_ON
    bne :+
    rts
:   lda #1
    sta SPEED
    lda IDLE_X
    bne :+
    lda #64
    sta IDLE_X
:   sec
    sbc P_BX
    bne :+
    lda IDLE_X                 ; turn at either end
    eor #(64 ^ 192)
    sta IDLE_X
    lda #0
:   jsr toward
    pha
    jsr face
    pla
    clc
    adc P_BX
    sta P_BX
    jsr painter_put
    lda #WALK
    sta SPEED
    rts
.endproc

; Score on the panel from the event.
.proc p_score
    .a16
    .i16
    ldx #ROW25+34
    ldy #15
@clear:
    stz a:0,x
    inx
    inx
    dey
    bne @clear
    ldx #ROW25+34
    lda #msg_score
    jsr put_rom
    lda EV_SCORE
    jmp put_num
.endproc

; The show: every stage waits for its snapshot from the solver.
.proc p_main
    .a16
    .i16
    jsr paint_init
    lda #EV_PLAN
    jsr wait_for
    jsr talk_plan
    lda #EV_NEAR
    jsr wait_for
    jsr paint_show
    lda #EV_PLACE
    jsr wait_for
    jsr place_show
    jsr p_score
    lda #EV_SCATTER
    jsr wait_for
    jsr touch_show
    jsr p_score
    jsr look_show
@critic:
    jsr wait_event
    cmp #EV_FINAL
    beq @final
    cmp #EV_FIND
    bne @critic
    jsr crit_finding
    jsr crit_wait
    jsr wait_event             ; the verdict
    jsr crit_verdict
    bra @critic
@final:
    jsr sign_off
    lda #1
    sta a:P_DONE
@park:
    jsr frame_wait
    bra @park
.endproc

; The host steps back to look before the critic passes.
.proc look_show
    .a16
    .i16
    jsr nar_new
    lda #msg_step_back
    jsr say
    jsr nar_push
    jsr step_back
    lda #1
    sta IDLE_ON
    jmp nar_wait
.endproc

; Critic finding, before the revision runs.
.proc crit_finding
    .a16
    .i16
    jsr nar_new
    lda EV_ISSUE
    and #$00ff
    ldy #find_words
    jsr say_table
    lda #CRIT_HOLD
    jsr nar_push_hold
    stz CW_STAGE
    lda a:NMI_COUNT
    sta CW_T0
    rts
.endproc

; While the solver revises, the painter works along the scene and the
; host talks over the work.
.proc crit_wait
    .a16
    .i16
@loop:
    lda a:EV_HEAD
    cmp a:EV_TAIL
    beq :+
    rts
:   jsr idle_step
    jsr frame_wait
    lda a:NMI_COUNT
    sec
    sbc CW_T0
    ldx CW_STAGE
    bne @second
    cmp #90
    bcc @loop
    lda #1                     ; first work line under the finding
    sta NB_ROW
    jsr nar_at
    lda EV_ISSUE
    and #$00ff
    ldy #work_a
    jsr say_table
    lda #CRIT_HOLD
    jsr nar_hold_more
    inc CW_STAGE
    bra @loop
@second:
    cpx #1
    bne @loop
    cmp #300
    bcc @loop
    jsr nar_new                ; second work line, a fresh page
    lda EV_ISSUE
    and #$00ff
    ldy #work_b
    jsr say_table
    lda #CRIT_HOLD
    jsr nar_push_hold
    inc CW_STAGE
    bra @loop
.endproc

; The revision lands: the host says what changed while the painter
; carries moved subjects and restrokes changed bands, then the score.
.proc crit_verdict
    .a16
    .i16
    lda CW_STAGE
    cmp #1
    bne @row
    jsr nar_new                ; the finding page is full
    bra @say
@row:
    lda #1
    sta NB_ROW
    jsr nar_at
@say:
    lda EV_KEPT
    bne :+
    lda #msg_undo
    jsr say
    bra @queued
:   lda EV_ACT
    cmp #1
    bne :+
    lda #msg_slide
    jsr say
    lda PRIMARY
    jsr say_obj
    lda #msg_over_dot
    jsr say
    bra @queued
:   cmp #4
    bne :+
    lda #msg_slide
    jsr say
    lda EV_P1
    jsr say_key
    lda #msg_over_dot
    jsr say
    bra @queued
:   cmp #6
    bne :+
    lda #msg_set
    jsr say
    lda EV_P1
    jsr say_key
    lda #msg_again
    jsr say
    bra @queued
:   cmp #8
    bne :+
    lda #msg_touches
    jsr say
    lda EV_P2
    beq @right
    lda #msg_left_dot
    bra @side
@right:
    lda #msg_right_dot
@side:
    jsr say
    bra @queued
:   cmp #9
    bcs @queued
    ldy #act_words
    jsr say_table
@queued:
    lda CW_STAGE
    cmp #1
    bne :+
    lda #CRIT_HOLD
    jsr nar_push_hold
    bra :++
:   lda #CRIT_HOLD
    jsr nar_hold_more
:   stz IDLE_ON
    jsr crit_land
    jsr p_score
    jsr nar_wait
    lda #1
    sta IDLE_ON
    rts
.endproc

; Queue the page with a hold of A fields.
.proc nar_push_hold
    .a16
    .i16
    pha
    jsr nar_push
    lda NQ_TAIL
    dec a
    and #15
    asl a
    tax
    pla
    sta a:NAR_HOLD,x
    rts
.endproc

; The current page grew; hold A fields once typed.
.proc nar_hold_more
    .a16
    .i16
    pha
    lda NB_SLOT
    asl a
    tax
    pla
    sta a:NAR_HOLD,x
    jmp nar_more
.endproc

; Carry each moved subject from where it was, then restroke every band
; whose cells changed, then the full scene.
.proc crit_land
    .a16
    .i16
    lda VNOBJ
    and #$00ff
    sta PS_N
    stz PS_I
@obj:
    lda PS_I
    cmp PS_N
    bcc :+
    jmp @strokes
:   OBJOFF
    lda a:VOBJS+O_FLAGS,x
    and #F_TILES
    beq :+
    jmp @next
:   lda a:VOBJS+O_X,x
    cmp a:OLDO+O_X,x
    bne @moved
    lda a:VOBJS+O_Y,x
    cmp a:OLDO+O_Y,x
    bne @moved
    jmp @next
@moved:
    lda PS_I
    sta CARRY_I
    lda a:OLDO+O_X,x
    sec
    sbc a:VOBJS+O_X,x
    sta CARRY_DX
    lda a:OLDO+O_Y,x
    sec
    sbc a:VOBJS+O_Y,x
    sta CARRY_DY
    lda #1
    sta CARRY_FIX
    phx
    jsr render_oam
    plx
    lda a:OLDO+O_W,x           ; to where it was
    and #$00ff
    lsr a
    clc
    adc a:OLDO+O_X,x
    jsr clamp_x
    sta WK_TX
    lda a:OLDO+O_H,x
    and #$00ff
    clc
    adc a:OLDO+O_Y,x
    sec
    sbc #16
    jsr clamp_y
    sta WK_TY
    phx
    jsr walk_to
    plx
    stz CARRY_FIX              ; and on to where it goes
    lda a:VOBJS+O_W,x
    and #$00ff
    lsr a
    clc
    adc a:VOBJS+O_X,x
    jsr clamp_x
    sta WK_TX
    lda a:VOBJS+O_H,x
    and #$00ff
    clc
    adc a:VOBJS+O_Y,x
    sec
    sbc #16
    jsr clamp_y
    sta WK_TY
    jsr carry_update
    jsr walk_to
    lda #$ffff
    sta CARRY_I
@next:
    inc PS_I
    jmp @obj
@strokes:
    lda #$8000
    sta CW_STAGE
    lda #0
    jsr reveal_layer
    lda #1
    jsr reveal_layer
    stz CW_STAGE
    jmp render_scene
.endproc

; Sign-off, then Wren signs the corner.
.proc sign_off
    .a16
    .i16
    stz IDLE_ON
    lda #$00ff
    sta SHOW_OBJ
    lda #$7fff
    sta DET_LIM
    jsr render_scene
    jsr p_score
    jsr nar_new
    lda #msg_bye_a
    jsr say
    jsr nar_row
    lda #msg_bye_b
    jsr say
    jsr nar_push
    lda #SIG_COL*8+4
    sta WK_TX
    lda #SIG_ROW*8-12
    sta WK_TY
    jsr walk_to
    stz PS_I
@letter:
    ldx PS_I
    lda f:sig_text,x
    and #$00ff
    beq @done
    tax
    lda f:char_map,x
    and #$00ff
    ora #$2000
    pha
    lda PS_I
    asl a
    tax
    pla
    sta a:LABELS+(SIG_ROW*32+SIG_COL)*2,x
    lda P_BX
    clc
    adc #8
    sta WK_TX
    lda #2
    sta SPEED
    jsr walk_to
    lda #WALK
    sta SPEED
    inc PS_I
    bra @letter
@done:
    jmp nar_wait
.endproc

sig_text: .byte "WREN", 0

; ---------------------------------------------------------------- lines
open_words: .addr msg_open_day, msg_open_dusk, msg_open_night
light_a: .addr msg_light_day_a, msg_light_dusk_a, msg_light_night_a, msg_light_room_a, msg_light_hall_a
light_b: .addr msg_light_day_b, msg_light_dusk_b, msg_light_night_b, msg_light_room_b, msg_light_hall_b
wash_a: .addr msg_wash_a
wash_b: .addr msg_wash_b
far_a: .addr msg_far_coast_a, msg_far_pond_a, msg_far_room_a
far_b: .addr msg_far_coast_b, msg_far_pond_b, msg_far_room_b
near_a: .addr msg_near_coast_a, msg_near_pond_a, msg_near_room_a
near_b: .addr msg_near_coast_b, msg_near_pond_b, msg_near_room_b
touch_a: .addr msg_touch_a, msg_touch_a
touch_b: .addr msg_touch_day_b, msg_touch_glow_b
third_words: .addr msg_third_left, msg_third_mid, msg_third_right
side_words: .addr msg_side_left, msg_side_mid, msg_side_right
find_words: .addr msg_f_look, msg_f_thirds, msg_f_horizon, msg_f_ground, msg_f_edge, msg_f_overlap, msg_f_relation, msg_f_seam, msg_f_repeat, msg_f_balance
work_a: .addr msg_w_look, msg_w_thirds_a, msg_w_horizon_a, msg_w_ground_a, msg_w_edge_a, msg_w_overlap_a, msg_w_relation_a, msg_w_seam_a, msg_w_repeat_a, msg_w_balance_a
work_b: .addr msg_w_look, msg_w_thirds_b, msg_w_horizon_b, msg_w_ground_b, msg_w_edge_b, msg_w_overlap_b, msg_w_relation_b, msg_w_seam_b, msg_w_repeat_b, msg_w_balance_b
act_words: .addr msg_a_try, msg_a_try, msg_a_nothird, msg_a_horizon, msg_a_try, msg_a_nospot, msg_a_try, msg_a_mend, msg_a_try

msg_open_day: .byte "THIS MORNING WE PAINT THE", 0
msg_open_dusk: .byte "THIS EVENING WE PAINT THE", 0
msg_open_night: .byte "TONIGHT WE PAINT THE", 0
msg_light_day_a: .byte "SOFT MORNING LIGHT.", 0
msg_light_day_b: .byte "CLEAN, FRESH COLORS.", 0
msg_light_dusk_a: .byte "THE SUN IS GOING DOWN.", 0
msg_light_dusk_b: .byte "WARM SKY, COOL SHADOWS.", 0
msg_light_night_a: .byte "THE MOON IS OUR LIGHT.", 0
msg_light_night_b: .byte "COOL BLUES, ONE WARM GLOW.", 0
msg_light_room_a: .byte "A QUIET ROOM AND", 0
msg_light_room_b: .byte "WARM LAMPLIGHT.", 0
msg_light_hall_a: .byte "A HUSHED GALLERY.", 0
msg_light_hall_b: .byte "SOFT LIGHT ON THE CASE.", 0
msg_eye: .byte "THE EYE SHOULD LAND ON THE", 0
msg_support: .byte ". THE REST HELPS.", 0
msg_third_left: .byte "THE LEFT THIRD.", 0
msg_third_mid: .byte "THE MIDDLE.", 0
msg_third_right: .byte "THE RIGHT THIRD.", 0
msg_side_left: .byte "LEFT", 0
msg_side_mid: .byte "MIDDLE", 0
msg_side_right: .byte "RIGHT", 0
msg_the: .byte "THE ", 0
msg_a: .byte "A ", 0
msg_dot: .byte ".", 0
msg_sits_on: .byte " SITS ON THE", 0
msg_goes_in: .byte " GOES IN THE", 0
msg_sits_high: .byte " SITS HIGH,", 0
msg_quiet: .byte "A QUIET LIGHT ABOVE.", 0
msg_keeps: .byte " KEEPS IT", 0
msg_company: .byte "COMPANY.", 0
msg_goes_on: .byte " GOES ON THE", 0
msg_to_balance: .byte " TO BALANCE IT.", 0
msg_wash_a: .byte "LET'S COVER THE SKY. DARK", 0
msg_wash_b: .byte "UP TOP, LIGHTER LOW DOWN.", 0
msg_far_coast_a: .byte "WAY BACK, A LOW SHORE.", 0
msg_far_coast_b: .byte "JUST A SHAPE, NO DETAIL.", 0
msg_far_pond_a: .byte "BEHIND IT, THE FAR BANK.", 0
msg_far_pond_b: .byte "JUST SHAPES, NO DETAIL.", 0
msg_far_room_a: .byte "FIRST THE WALL. ONE BIG", 0
msg_far_room_b: .byte "FLAT COLOR.", 0
msg_near_coast_a: .byte "WATER IS FLAT, SO THE", 0
msg_near_coast_b: .byte "STROKES GO SIDEWAYS.", 0
msg_near_pond_a: .byte "THE POND IS FLAT, SO THE", 0
msg_near_pond_b: .byte "STROKES GO SIDEWAYS.", 0
msg_near_room_a: .byte "NOW THE FLOOR. LONG", 0
msg_near_room_b: .byte "STROKES, SIDE TO SIDE.", 0
msg_in_goes: .byte "IN GOES THE ", 0
msg_on_the: .byte ", ON", 0
msg_star: .byte " THE STAR.", 0
msg_sets: .byte " SETS THE SCENE.", 0
msg_up_high: .byte " GOES UP HIGH.", 0
msg_lights: .byte "IT LIGHTS EVERYTHING.", 0
msg_touch_a: .byte "NOW THE LITTLE THINGS", 0
msg_touch_day_b: .byte "THAT BRING IT TO LIFE.", 0
msg_touch_glow_b: .byte "THAT MAKE IT GLOW.", 0
msg_step_back: .byte "LET'S STEP BACK AND LOOK.", 0
msg_f_look: .byte "HMM, LET ME LOOK AGAIN.", 0
msg_f_thirds: .byte "HMM, IT IS OFF THE THIRDS.", 0
msg_f_horizon: .byte "HMM, THE HORIZON SPLITS IT.", 0
msg_f_ground: .byte "HMM, SOMETHING IS FLOATING.", 0
msg_f_edge: .byte "HMM, IT CROWDS THE EDGE.", 0
msg_f_overlap: .byte "HMM, THINGS ARE TOO TIGHT.", 0
msg_f_relation: .byte "HMM, THAT IS NOT THE PLAN.", 0
msg_f_seam: .byte "HMM, I SEE A HARD SEAM.", 0
msg_f_repeat: .byte "HMM, THAT PATTERN REPEATS.", 0
msg_f_balance: .byte "HMM, ONE SIDE FEELS HEAVY.", 0
msg_slide: .byte "SLIDE THE ", 0
msg_over_dot: .byte " OVER.", 0
msg_set: .byte "SET THE ", 0
msg_again: .byte " AGAIN.", 0
msg_touches: .byte "A FEW TOUCHES ON THE ", 0
msg_left_dot: .byte "LEFT.", 0
msg_right_dot: .byte "RIGHT.", 0
msg_a_try: .byte "LET'S TRY SOMETHING.", 0
msg_a_nothird: .byte "NO BETTER THIRD FOR IT.", 0
msg_a_horizon: .byte "LET'S SHIFT THE HORIZON.", 0
msg_a_nospot: .byte "NO BETTER SPOT FOR IT.", 0
msg_a_mend: .byte "A FEW STROKES TO MEND IT.", 0
msg_undo: .byte "TRIED IT. I LIKED IT BEFORE.", 0
msg_w_look: .byte "LET ME THINK ABOUT THAT.", 0
msg_w_thirds_a: .byte "LET'S FIND IT A BETTER SPOT.", 0
msg_w_thirds_b: .byte "TRYING A FEW PLACES.", 0
msg_w_horizon_a: .byte "LET'S MOVE IT A LITTLE.", 0
msg_w_horizon_b: .byte "SCRAPING THE OLD LINE BACK.", 0
msg_w_ground_a: .byte "IT NEEDS SOMETHING UNDER IT.", 0
msg_w_ground_b: .byte "LET'S GIVE IT GROUND.", 0
msg_w_edge_a: .byte "LET'S BRING IT IN A BIT.", 0
msg_w_edge_b: .byte "THE EDGE PULLS THE EYE.", 0
msg_w_overlap_a: .byte "LET'S GIVE THEM ROOM.", 0
msg_w_overlap_b: .byte "A LITTLE AIR BETWEEN THEM.", 0
msg_w_relation_a: .byte "LET'S PUT IT BACK IN PLACE.", 0
msg_w_relation_b: .byte "CHECKING THE PLAN AGAIN.", 0
msg_w_seam_a: .byte "LET'S SOFTEN THAT EDGE.", 0
msg_w_seam_b: .byte "BLENDING IT IN SLOWLY.", 0
msg_w_repeat_a: .byte "LET'S BREAK IT UP A BIT.", 0
msg_w_repeat_b: .byte "A LITTLE VARIETY HELPS.", 0
msg_w_balance_a: .byte "LET'S EVEN IT OUT.", 0
msg_w_balance_b: .byte "WEIGHING LEFT AGAINST RIGHT.", 0
msg_bye_a: .byte "THAT IS OUR PAINTING.", 0
msg_bye_b: .byte "I'LL SIGN IT. TAKE CARE.", 0
msg_l_sky: .byte "SKY", 0
msg_l_water: .byte "WATER", 0
msg_l_land: .byte "LAND", 0
msg_l_floor: .byte "FLOOR", 0
msg_l_wall: .byte "WALL", 0
