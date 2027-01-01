// Stable DSP control IDs and conservative ranges valid at every supported sample rate.
const slider=(id,label,min,max,step,value,unit='')=>({id,label,min,max,step,value,unit});
const frequency=slider(0,'Frequency',40,2000,1,220,' Hz');
const cutoff=slider(6,'Cutoff',5,3500,1,1000,' Hz');
const resonance=slider(7,'Resonance',.5,12,.01,Math.SQRT1_2);
const shaper=[{id:17,label:"Oversample (auto)",value:0,toggle:true,restart:true},{...slider(18,"Drive",.1,20,.1,1,"×"),restart:true},{...slider(19,"Mix",0,1,.01,1),restart:true}];
const resetPhase=slider(21,"Reset phase",0,1,.01,0," cycles");
const randomControls=[slider(28,"Rate",.01,40,.01,2," Hz"),{...slider(29,"Seed",0,65535,1,1),restart:true,integer:true}];
const envelopeControls=[{id:41,label:"Loop while gate held",value:0,toggle:true,restart:true},{...slider(42,"Retrigger (0 reset, 1 continue, 2 ignore)",0,2,1,0),restart:true,integer:true},{...slider(32,"Segments",1,4,1,4),restart:true,integer:true},...[[.02,1],[.18,.5],[.22,.5],[.30,0]].flatMap(([seconds,target],i)=>[{...slider(33+i*2,"Point "+(i+1)+" duration",0,30,.001,seconds," s"),restart:true},{...slider(34+i*2,"Point "+(i+1)+" level",0,1,.01,target),restart:true}])];
const adsrControls=[slider(43,"Attack curve",0,1,.01,0),slider(44,"Release curve",0,1,.01,0),slider(45,"Attack",0,30,.001,.01," s"),slider(46,"Decay",0,30,.001,.2," s"),slider(47,"Sustain",0,1,.01,.65),slider(48,"Release",0,30,.001,.3," s")].map(c=>({...c,restart:true}));
const gateControls=[{...slider(55,"Gate threshold",.01,1,.01,.5),restart:true},{...slider(56,"Gate hysteresis",0,1,.01,0),restart:true}];
const patternSteps=()=>Array.from({length:8},(_,i)=>[
 slider(206+i,"Step "+(i+1)+" pitch",-4,4,.01,0," oct"),
 slider(214+i,"Step "+(i+1)+" accent (0 rest)",0,1,.01,0),
 slider(222+i,"Step "+(i+1)+" gate duration",.001,2,.001,.05," s"),
 slider(230+i,"Step "+(i+1)+" glide",0,2,.001,0," s"),
 {...slider(238+i,"Step "+(i+1)+" ratchets",1,8,1,1),integer:true},
 {...slider(246+i,"Step "+(i+1)+" probability",0,100,1,100,"%"),integer:true},
 {...slider(254+i,"Step "+(i+1)+" condition (0 always, 1 even, 2 odd, 3 first, 4 fourth)",0,4,1,0),integer:true},
]).flat().map(c=>({...c,restart:true}));
const midiRoute=[{...slider(341,"Input channel bitmask",0,65535,1,65535),integer:true,restart:true},{...slider(342,"Destination channel (16 preserve)",0,16,1,16),integer:true,restart:true}];
const noteRange=[{...slider(346,"Note range endpoint A",0,127,1,0),integer:true,restart:true},{...slider(347,"Note range endpoint B",0,127,1,127),integer:true,restart:true}];
const tuningControls=[{...slider(736,"Reference MIDI note",0,127,1,69),integer:true,restart:true},{...slider(737,"Reference frequency",220,880,1,440," Hz"),restart:true},{...slider(344,"Fractional scale degree offset",-12,12,.01,0),restart:true},{...slider(345,"Equal octave divisions",1,128,1,12),integer:true,restart:true}];
const panels={
 "Euclidean gate sequencer":[{...slider(729,"Accents (clamped to active pulses)",0,64,1,0),integer:true,restart:true},{...slider(730,"Accent rotation",0,63,1,0),integer:true,restart:true},{...slider(725,"Steps",1,64,1,16),integer:true,restart:true},{...slider(726,"Pulses (clamped to steps)",0,64,1,0),integer:true,restart:true},{...slider(727,"Rotation",0,63,1,0),integer:true,restart:true},{...slider(728,"Gate seconds",.00001,1,.00001,.05),restart:true}],
 "Transport bar counter":[{...slider(724,"Beats per bar",1,32,1,4),integer:true,restart:true}],
 "Clock divide / multiply":[{...slider(723,"Subdivision phase offset (permille)",0,999,1,0),integer:true,restart:true},{...slider(720,"Clock numerator",1,64,1,1),integer:true,restart:true},{...slider(721,"Clock denominator",1,64,1,1),integer:true,restart:true},{...slider(722,"Swing first interval (permille)",500,750,1,500),integer:true,restart:true}],
 "Coupled string resonators":[slider(646,"Left resonance",20,4000,1,220," Hz"),slider(647,"Right resonance",20,4000,1,330," Hz"),slider(648,"Decay T60",.05,10,.01,1.5," s"),slider(649,"Sympathetic coupling",0,.5,.01,.15),slider(650,"Loop damping",0,.99,.01,.25),slider(652,"Right decay ratio",.25,4,.01,1,"×"),slider(653,"Right damping bias",-.5,.5,.01,0)].map(c=>({...c,restart:true})).concat({id:651,label:"Invert cross coupling",value:0,toggle:true,restart:true}),
 "Stereo latency alignment":[{...slider(641,"Alignment delay (frames)",0,16384,1,1024," frames"),integer:true,restart:true}],
 "Spectral flux detector":[{...slider(639,"Rise threshold",.001,1,.001,.1),restart:true},{...slider(640,"Retrigger holdoff",0,500,1,50," ms"),restart:true}],
 "Stereo three-band spectral delay":[{...slider(630,"Low crossover",0,192000,1,500," Hz"),restart:true},{...slider(631,"High crossover",0,192000,1,4000," Hz"),restart:true},...["Low","Mid","High"].map((n,i)=>({...slider(632+i,n+" delay (hops)",0,16,1,0),integer:true,restart:true})),...["Low","Mid","High"].map((n,i)=>({...slider(635+i,n+" feedback",-.9,.9,.01,0),restart:true})),slider(638,"Wet mix (latency aligned)",0,1,.01,1)],
 "Stereo spectral bin shift":[{...slider(628,"Shift (FFT bins)",-64,64,1,0),integer:true,restart:true},slider(629,"Wet mix (latency aligned)",0,1,.01,1)],
 "Stereo selective spectral hold":[{...slider(624,"Hold low edge",0,192000,1,500," Hz"),restart:true},{...slider(625,"Hold high edge",0,192000,1,2000," Hz"),restart:true},{...slider(626,"Hold release",10,2000,1,100," ms"),restart:true},slider(627,"Wet mix (latency aligned)",0,1,.01,1)],
 "Stereo envelope vocoder":[{id:617,label:"Use 16 bands",value:0,toggle:true,restart:true},{...slider(618,"Lowest band",80,16000,1,80," Hz"),restart:true},{...slider(619,"Highest band",80,16000,1,8000," Hz"),restart:true},{...slider(620,"Band quality",.5,12,.1,4),restart:true},{...slider(621,"Envelope attack",0,2000,1,10," ms"),restart:true},{...slider(622,"Envelope release",0,2000,1,100," ms"),restart:true},slider(623,"Wet mix",0,1,.01,1)],
 "Stereo spectral magnitude morph":[slider(614,"Magnitude morph A to B",0,1,.01,0),{id:615,label:"Use B phase reference",value:0,toggle:true,restart:true},slider(616,"Wet mix (latency aligned)",0,1,.01,1)],
 "Stereo spectral gate":[{...slider(609,"Bin threshold",-90,0,1,-60," dBFS"),restart:true},{...slider(610,"Gain floor",-90,0,1,-60," dB"),restart:true},{...slider(611,"Open smoothing",0,2000,1,10," ms"),restart:true},{...slider(612,"Close smoothing",0,2000,1,100," ms"),restart:true},slider(613,"Wet mix (latency aligned)",0,1,.01,1)],
 "Stereo spectral band":[{...slider(604,"Band low edge",0,192000,1,0," Hz"),restart:true},{...slider(605,"Band high edge",0,192000,1,192000," Hz"),restart:true},{...slider(606,"Transition width",0,4000,1,0," Hz"),restart:true},{id:607,label:"Reject band",value:0,toggle:true,restart:true},slider(608,"Wet mix (latency aligned)",0,1,.01,1)],
 "Granular WAV cloud":[{...slider(597,"Grain density",1,100,1,20," /s"),restart:true},{...slider(598,"Grain length",10,250,1,80," ms"),restart:true},slider(599,"Source position (+ input 1 CV)",0,1,.001,0),{...slider(600,"Position variation",0,1,.01,.1),restart:true},{...slider(601,"Grain pitch",-24,24,.01,0," semitones"),restart:true},slider(602,"Level",0,1,.01,1),{...slider(603,"Variation seed",0,65535,1,1),integer:true,restart:true}],
 "Voltage-controlled WAV scrub":[slider(586,"Position (+ input 1 CV)",0,1,.001,0),slider(587,"Position CV depth",-1,1,.01,1),{...slider(588,"Region A",0,1,.001,0),restart:true},{...slider(589,"Region B",0,1,.001,1),restart:true},slider(590,"Level",0,1,.01,1),{id:591,label:"Cubic interpolation",value:0,toggle:true,restart:true}],
 "Linked stereo automatic gain":[...[slider(572,"Target RMS",-40,-6,1,-20," dB"),slider(573,"Maximum boost",0,24,1,12," dB"),slider(574,"Maximum cut",0,24,1,12," dB"),slider(575,"RMS averaging",1,1000,1,100," ms"),slider(576,"Gain reduction",0,2000,1,20," ms"),slider(577,"Gain recovery",0,2000,1,500," ms")].map(c=>({...c,restart:true})),slider(578,"Wet mix",0,1,.01,1),{id:579,label:"External sidechain (input 3)",value:0,toggle:true,restart:true}],
 "Frequency-selective stereo width":[slider(568,"Side crossover",20,16000,1,250," Hz"),slider(569,"Low width",0,2,.01,1),slider(570,"High width",0,2,.01,1),slider(571,"Wet mix",0,1,.01,1)],
 "Stereo mid-side DC removal":[slider(564,"Path A cutoff (left or mid)",1,100,.1,10," Hz"),slider(565,"Path B cutoff (right or side)",1,100,.1,10," Hz"),{...slider(566,"Mode (0 L/R, 1 M/S, 2 mid only, 3 side only)",0,3,1,0),restart:true,integer:true},slider(567,"Wet mix",0,1,.01,1)],
 "Stereo oversampled waveshaper":[slider(559,"Drive",.1,20,.1,1,"×"),slider(560,"Wet mix",0,1,.01,1),slider(561,"Input bias",-1,1,.01,0),{...slider(562,"Curve (0 soft, 1 rational, 2 cubic, 3 arctan, 4 fold)",0,4,1,0),restart:true,integer:true},{id:563,label:"Oversampling (auto)",value:1,toggle:true,restart:true}],
 "Stereo dual shelf EQ":[slider(554,"Low shelf frequency",20,16000,1,250," Hz"),slider(555,"High shelf frequency",20,16000,1,4000," Hz"),slider(556,"Low shelf gain",-18,18,.1,0," dB"),slider(557,"High shelf gain",-18,18,.1,0," dB"),slider(558,"Wet mix",0,1,.01,1)],
 "Stereo parametric peaking EQ":[slider(550,"Center frequency",20,16000,1,1000," Hz"),slider(551,"Peak Q",.5,8,.01,1),slider(552,"Peak gain",-18,18,.1,0," dB"),slider(553,"Wet mix",0,1,.01,1)],
 "Stereo band-pass notch morph":[slider(546,"Center frequency",20,16000,1,1000," Hz"),slider(547,"Resonance Q",.5,8,.01,1),slider(548,"Response (0 band-pass, 1 notch)",0,1,.01,0),slider(549,"Wet mix",0,1,.01,1)],
 "Stereo comb flanger":[slider(539,"Sweep rate",.01,10,.01,.25," Hz"),slider(540,"Center delay",.5,5,.1,2," ms"),slider(541,"Relative sweep depth",0,.75,.01,.5),slider(542,"Phase spread",0,1,.01,.5," cycles"),slider(543,"Feedback",-.9,.9,.01,.2),slider(544,"Wet mix",0,1,.01,.5),{id:545,label:"External bipolar sweep (input 3)",value:0,toggle:true,restart:true}],
 "Stereo precedence microdelay":[slider(536,"Signed channel delay",-40,40,.1,12," ms"),slider(537,"Wet mix",0,1,.01,.5),slider(538,"Original mono anchor",0,1,.01,0)],
 "Bounded random walk":[slider(532,"Step rate",.01,50,.01,2," Hz"),slider(533,"Step amount",0,1,.01,.2),slider(534,"Slew time",0,10,.01,.1," s"),{...slider(535,"Seed",0,65535,1,1),restart:true,integer:true}],
 "Attack hold release envelope":[...[slider(526,"Attack",0,30,.001,.01," s"),slider(527,"Minimum hold",0,30,.001,.1," s"),slider(528,"Release",0,30,.001,.2," s"),slider(529,"Curvature",.25,4,.01,1)].map(c=>({...c,restart:true})),{id:530,label:"Hold while gate high",value:1,toggle:true,restart:true},{...slider(531,"Retrigger (0 reset, 1 continue, 2 ignore)",0,2,1,0),restart:true,integer:true}],
 "Clocked sequential switch":[{id:523,label:"Reverse direction",value:0,toggle:true,restart:true},{id:524,label:"Smooth transitions",value:1,toggle:true,restart:true},{...slider(525,"Initial lane (0 A, 1 B, 2 C)",0,2,1,0),restart:true,integer:true}],
 "CV-addressed signal selector":[slider(521,"Address hysteresis",0,.1,.005,.025),{id:522,label:"Smooth transitions",value:1,toggle:true,restart:true}],
 "Pulse width and period":[{...slider(519,"Missing pulse timeout",.01,10,.01,2," s"),restart:true},{id:520,label:"Duty fraction instead of width",value:0,toggle:true,restart:true}],
 "Queued trigger delay":[{...slider(518,"Delay time",0,2000,1,100," ms"),restart:true}],
 "Triggered pulse burst":[{...slider(515,"Pulse count",1,16,1,4),restart:true,integer:true},{...slider(516,"Pulse spacing",1,1000,1,20," ms"),restart:true},{id:517,label:"Restart on trigger",value:1,toggle:true,restart:true}],
 "Stereo peak and RMS follower":[slider(511,"Peak attack",0,2000,1,5," ms"),slider(512,"Peak release",0,2000,1,100," ms"),slider(513,"RMS envelope",1,2000,1,50," ms"),{...slider(514,"Source (0 linked, 1 left, 2 right, 3 mid)",0,3,1,0),restart:true,integer:true}],
 "Hysteretic bipolar logic":[{...slider(508,"Operation (0 AND, 1 OR, 2 XOR, 3 NAND)",0,3,1,0),restart:true,integer:true},slider(509,"Threshold",-10,10,.01,0),slider(510,"Hysteresis half width",0,2,.01,.1)],
 "Clock multiplier":[...[slider(506,"Pulses per period",1,8,1,2),slider(507,"Missing clock timeout",1,8,1,2," periods")].map(c=>({...c,restart:true,integer:true}))],
 "Clocked random scale step":[...[slider(502,"Seed",0,65535,1,1),slider(503,"Semitone bitmask",1,4095,1,4095),slider(504,"Root offset",-24,24,1,0," st"),slider(505,"Octaves",1,4,1,1)].map(c=>({...c,restart:true,integer:true}))],
 "Dual sample and hold":[{id:499,label:"Shared trigger (input 3)",value:0,toggle:true,restart:true},...[[500,"Initial A"],[501,"Initial B"]].map(([id,label])=>({...slider(id,label,-16,16,.01,0),restart:true}))],
 "Stereo A/B crossfader":[slider(497,"A/B blend",0,1,.01,0),slider(498,"Law (0 linear, 1 equal power)",0,1,.01,1)],
 "Asymmetric curve slew":[slider(494,"Rise time",0,10,.01,.1," s"),slider(495,"Fall time",0,10,.01,.2," s"),{id:496,label:"Exponential response",value:0,toggle:true,restart:true}],
 "Hysteretic window comparator":[slider(491,"Center",-10,10,.01,0),slider(492,"Entry half width",0,10,.01,.5),slider(493,"Exit margin",0,2,.01,.1)],
 "Linked stereo RMS gate":[...[slider(483,"Open threshold",-80,0,1,-30," dB"),slider(484,"Hysteresis",0,24,1,6," dB"),slider(485,"RMS envelope",1,200,1,10," ms"),slider(486,"Open attack",0,2000,1,5," ms"),slider(487,"Hold",0,1000,1,50," ms"),slider(488,"Close release",0,2000,1,100," ms")].map(c=>({...c,restart:true})),slider(489,"Closed floor",0,1,.01,0),{id:490,label:"External sidechain (input 3)",value:0,toggle:true,restart:true}],
 "Linked stereo transient shaper":[slider(477,"Attack emphasis",-1,1,.01,0),slider(478,"Sustain emphasis",-1,1,.01,0),slider(479,"Wet mix",0,1,.01,1),{...slider(480,"Fast envelope",.1,10,.1,1," ms"),restart:true},{...slider(481,"Slow envelope",15,200,1,30," ms"),restart:true},{id:482,label:"External sidechain (input 3)",value:0,toggle:true,restart:true}],
 "Stereo tilt equalizer":[slider(474,"Pivot frequency",20,12000,1,1000," Hz"),slider(475,"Shelf difference",-24,24,.5,0," dB"),slider(476,"Wet mix",0,1,.01,1)],
 "Stereo variable-slope filter":[slider(469,"Cutoff frequency",20,16000,1,1000," Hz"),slider(470,"Stage resonance Q",.5,4,.01,Math.SQRT1_2),slider(471,"Response (0 low-pass, 1 high-pass)",0,1,.01,0),slider(472,"Slope (0 12 dB, 1 24 dB)",0,1,.01,0),slider(473,"Wet mix",0,1,.01,1)],
 "Stereo four-stage phaser":[slider(463,"Modulation rate",.01,10,.01,.3," Hz"),slider(464,"Center frequency",100,4000,1,1000," Hz"),slider(465,"Sweep depth",0,3,.01,1.4," oct"),slider(466,"Phase spread",0,1,.01,.5," cycles"),slider(467,"Feedback",-.85,.85,.01,.2),slider(468,"Wet mix",0,1,.01,.5)],
 "Tuned comb filter":[slider(458,"Comb frequency",20,4000,1,440," Hz"),slider(459,"Feedforward",-1,1,.01,-.5),slider(460,"Feedback",-.95,.95,.01,.5),slider(461,"Loop damping",0,.99,.01,.1),slider(462,"Wet mix",0,1,.01,1)],
 "Stereo tremolo / autopan":[{id:452,label:"Equal-power autopan",value:0,toggle:true,restart:true},slider(453,"Free modulation rate",.01,20,.01,2," Hz"),slider(454,"Depth",0,1,.01,.5),{...slider(455,"Shape (0 sine, 1 triangle, 2 pulse)",0,2,1,0),integer:true,restart:true},{...slider(456,"Tempo division (0 free, 1 quarter, 2 half, 3 one, 4 two, 5 four cycles/beat)",0,5,1,0),integer:true,restart:true},slider(457,"Reset phase",0,1,.01,0," cycles")],
 "Stereo chorus ensemble":[slider(446,"Modulation rate",.01,10,.01,.35," Hz"),slider(447,"Center delay",12.5,35,.1,15," ms"),slider(448,"Modulation depth",0,12,.1,3," ms"),slider(449,"Phase spread",0,1,.01,.5," cycles"),slider(450,"Feedback",-.8,.8,.01,0),slider(451,"Wet mix",0,1,.01,.5)],
 "Cross-feedback freeze delay":[...[slider(438,"Left delay",1,2000,1,250," ms"),slider(439,"Right delay",1,2000,1,375," ms"),slider(440,"Feedback",0,.95,.01,.45),slider(441,"Cross rotation",0,1,.01,.5),slider(442,"Damping",0,.99,.01,.2),slider(443,"Diffusion coefficient",-.85,.85,.01,.5),slider(444,"Wet mix",0,1,.01,.5)].map(c=>({...c,restart:true})),{id:445,label:"Freeze tail",value:0,toggle:true}],
 "Ducking stereo delay":[...[slider(428,"Left delay",1,2000,1,250," ms"),slider(429,"Right delay",1,2000,1,375," ms"),slider(430,"Feedback",-.95,.95,.01,.35),slider(431,"Damping",0,.99,.01,.2),slider(432,"Wet mix",0,1,.01,.5),slider(433,"Duck threshold",-80,0,1,-24," dB"),slider(434,"Duck depth",0,60,1,18," dB"),slider(435,"Duck attack",0,2,.001,.01," s"),slider(436,"Duck release",0,2,.001,.2," s")].map(c=>({...c,restart:true})),{id:437,label:"External sidechain (input 3)",value:0,toggle:true,restart:true}],
 "Continuous waveform morph":[slider(423,"Frequency",20,20000,1,220," Hz"),slider(424,"Shape (0 sine, 1 triangle, 2 saw, 3 pulse)",0,3,.01,0),slider(425,"Pulse width",.05,.95,.01,.5),slider(426,"Reset phase",0,1,.01,0," cycles"),slider(427,"Amplitude",0,1,.01,.5)],
 "Quadrature oscillator":[slider(419,"Frequency",20,20000,1,220," Hz"),slider(420,"Reset phase",0,1,.01,0," cycles"),slider(421,"Amplitude",0,1,.01,.5)].map(c=>({...c,restart:true})),
 "Subharmonic crossing divider":[{...slider(415,"Division",2,16,1,2),integer:true,restart:true},{...slider(416,"Crossing threshold",.001,1,.001,.05),restart:true},{...slider(417,"Silence timeout",.01,2,.01,.2," s"),restart:true},{...slider(418,"Output level",0,1,.01,.5),restart:true}],
 "Sample / bit reducer":[{...slider(409,"Bit depth",2,24,1,8),integer:true,restart:true},{...slider(410,"Hold samples",1,1024,1,4),integer:true,restart:true},{...slider(411,"Wet mix",0,1,.01,1),restart:true},{id:412,label:"Enable triangular dither",value:0,toggle:true,restart:true},{...slider(413,"Dither seed",0,65535,1,1),integer:true,restart:true},{...slider(414,"Error feedback",0,1,.01,0),restart:true}],
 "Stereo harmonic exciter":[...[slider(403,"Harmonic crossover",80,10000,1,1200," Hz"),slider(404,"Drive",.1,8,.1,3,"×"),slider(405,"Excitation amount",0,1,.01,.4),slider(406,"Even harmonic blend",0,1,.01,.25),slider(408,"Wet mix",0,1,.01,1)].map(c=>({...c,restart:true})),{id:407,label:"Match wet level",value:1,toggle:true,restart:true}],
 "Inharmonic modal percussion":[slider(389,"Base frequency",20,2000,1,220," Hz"),...[[1,.8,.8],[1.47,.6,.5],[2.31,.3,.35],[3.72,.15,.2]].flatMap(([ratio,decay,level],i)=>[slider(390+i,"Mode "+(i+1)+" ratio",.5,12,.01,ratio,"×"),slider(394+i,"Mode "+(i+1)+" T60",.01,10,.01,decay," s"),slider(398+i,"Mode "+(i+1)+" level",0,1,.01,level)]),slider(402,"Gate strike",0,1,.01,.5)].map(c=>({...c,restart:true})),
 "Driven waveguide resonator":[...[
 slider(383,"Frequency",20,4000,1,220," Hz"),slider(384,"Loop reflection",0,.98,.01,.9),slider(385,"Loop damping",0,.99,.01,.25),slider(386,"Junction drive",.1,8,.1,3,"×"),slider(387,"Pressure amount",0,1,.01,.5),slider(645,"Pressure smoothing",0,500,1,0," ms")
 ].map(c=>({...c,restart:true})),{id:388,label:"Reed-like polarity",value:0,toggle:true,restart:true}],
 "Plucked string resonator":[...[
 slider(378,"Frequency",20,4000,1,220," Hz"),slider(379,"Decay T60",.05,10,.01,1.5," s"),slider(380,"Loop damping",0,.99,.01,.5),slider(381,"Gate excitation",0,1,.01,.2),slider(642,"Pickup position",.05,.95,.01,.5),slider(643,"Differential pickup amount",0,1,.01,0),slider(644,"Excitation smoothing",0,.95,.01,0)
 ].map(c=>({...c,restart:true})),{...slider(382,"Noise seed",0,65535,1,1),integer:true,restart:true}],
 "Stereo allpass diffusion":[...[
 slider(374,"Delay scale",.25,2,.01,1,"×"),slider(375,"Allpass coefficient",-.85,.85,.01,.55),slider(377,"Wet mix",0,1,.01,.5)
 ].map(c=>({...c,restart:true})),{...slider(376,"Stages",1,4,1,4),integer:true,restart:true}],
 "Linked stereo dynamic EQ":[slider(367,"Center frequency",20,16000,1,1000," Hz"),slider(368,"Bandwidth Q",.5,12,.01,2),slider(369,"Threshold",-80,0,1,-24," dB"),slider(370,"Transition span",1,48,1,12," dB"),slider(371,"Maximum band change",-18,18,.5,-6," dB"),slider(372,"Attack",0,2,.001,.01," s"),slider(373,"Release",0,2,.001,.1," s")].map(c=>({...c,restart:true})),
 "Linked stereo de-esser":[slider(361,"Crossover frequency",500,12000,10,6000," Hz"),slider(362,"Threshold",-80,0,1,-24," dB"),slider(363,"Ratio",1,20,.1,4,"×"),slider(364,"Attack",0,2,.001,.002," s"),slider(365,"Release",0,2,.001,.05," s"),slider(366,"Maximum attenuation",0,36,1,12," dB")].map(c=>({...c,restart:true})),
 "Linked stereo expander":[...[
 slider(354,"Threshold",-80,0,1,-30," dB"),slider(355,"Ratio",1,20,.1,2,"×"),
 slider(356,"Soft knee",0,24,1,6," dB"),slider(357,"Open attack",0,2,.001,.01," s"),
 slider(358,"Close release",0,2,.001,.1," s"),slider(359,"Maximum attenuation",0,80,1,60," dB")
 ].map(c=>({...c,restart:true})),{id:360,label:"External sidechain (input 3)",value:0,toggle:true,restart:true}],
 "Stereo calibration probe":[{id:350,label:"Enable calibration tone",value:0,toggle:true,restart:true},{...slider(351,"Calibration frequency",20,20000,1,1000," Hz"),restart:true},{...slider(352,"Calibration peak level",0,1,.01,.1),restart:true},{...slider(353,"Channel mode (0 L, 1 R, 2 aligned, 3 inverted)",0,3,1,2),integer:true,restart:true}],
 "MIDI packet output":[{...slider(348,"Output channel (0–15)",0,15,1,0),integer:true,restart:true},{...slider(349,"Note velocity",1,127,1,100),integer:true,restart:true}],
 "MIDI note / gate":[{...slider(735,"Legato glide seconds",0,2,.001,0," s"),restart:true},{...slider(731,"Note priority (0 last, 1 low, 2 high)",0,2,1,0),integer:true,restart:true},...midiRoute,...noteRange,...tuningControls,{...slider(343,"Mono channel (0–15)",0,15,1,0),integer:true,restart:true}],
 "Polyphonic voice bank":[{...slider(732,"Steal policy (0 released first, 1 oldest, 2 quietest)",0,2,1,0),integer:true,restart:true},{...slider(733,"Allow voice stealing",0,1,1,0),integer:true,restart:true},{...slider(734,"Voice limit",1,16,1,8),integer:true,restart:true},...midiRoute,...noteRange,...tuningControls],
 "MIDI CC mapping":[{...slider(337,"Channel (0–15)",0,15,1,0),integer:true,restart:true},{...slider(338,"Controller (0–119)",0,119,1,1),integer:true,restart:true},{...slider(339,"Minimum CV",-10,10,.01,0),restart:true},{...slider(340,"Maximum CV",-10,10,.01,1),restart:true},...midiRoute],
 "Cellular grid sequencer":[...Array.from({length:8},(_,i)=>({...slider(326+i,"Seed row "+(i+1),0,255,1,0),integer:true,restart:true})),{...slider(334,"Scan row (0–7)",0,7,1,0),integer:true,restart:true},{...slider(335,"Gate duration",.001,2,.001,.05," s"),restart:true},{id:336,label:"Wrap edges",value:0,toggle:true,restart:true}],
 "Accent pattern sequencer":[...Array.from({length:16},(_,i)=>({...slider(704+i,(i<8?"A ":"B ")+"step "+(i%8+1)+" gate delay",0,.5,.001,0," s"),restart:true})),{...slider(702,"A rest mask (8 steps)",0,255,1,0),integer:true,restart:true},{...slider(703,"B rest mask (8 steps)",0,255,1,0),integer:true,restart:true},{...slider(700,"A direction (0 forward, 1 reverse, 2 ping-pong, 3 shuffle)",0,3,1,0),integer:true,restart:true},{...slider(701,"B direction (0 forward, 1 reverse, 2 ping-pong, 3 shuffle)",0,3,1,0),integer:true,restart:true},{...slider(205,"Pattern length",1,8,1,8),integer:true,restart:true},{...slider(262,"Probability seed",0,65535,1,0),integer:true,restart:true},{...slider(263,"Pitch length (0 follows gate)",0,8,1,0),integer:true,restart:true},{...slider(264,"Pitch clock divisor",1,8,1,1),integer:true,restart:true},{...slider(265,"Gate clock divisor",1,8,1,1),integer:true,restart:true},{...slider(266,"B pattern length",1,8,1,8),integer:true,restart:true},{...slider(267,"Chain (0 A, 1 B, 2 A then B, 3 B then A)",0,3,1,0),integer:true,restart:true},{...slider(268,"A repeats",1,8,1,1),integer:true,restart:true},{...slider(269,"B repeats",1,8,1,1),integer:true,restart:true},...patternSteps(),...patternSteps().map(c=>({...c,id:c.id+64,label:"B "+c.label}))],
 "Polyphonic WAV sampler":[{...slider(595,"Voice center pan",-1,1,.01,0),restart:true},{...slider(596,"Voice stereo spread",0,1,.01,0),restart:true},{...slider(594,"Velocity curve (input 4)",.25,4,.01,1),restart:true},{...slider(592,"Voice attack",0,2000,1,0," ms"),restart:true},{...slider(593,"Voice end fade",0,2000,1,0," ms"),restart:true},{id:581,label:"Cubic interpolation",value:0,toggle:true,restart:true},{...slider(200,"Voice limit",1,16,1,4),integer:true,restart:true},slider(201,"Level",0,1,.01,1),{...slider(202,"Equal slices",1,64,1,1),integer:true,restart:true},slider(203,"Pitch (+ input 2 octaves)",-24,24,.01,0," semitones"),slider(204,"Slice position (+ input 3 CV)",0,1,.001,0)],
 "WAV sample player":[{id:584,label:"Release on falling gate",value:0,toggle:true,restart:true},{...slider(585,"Gate release",0,2000,1,0," ms"),restart:true},{id:583,label:"Ping-pong loop",value:0,toggle:true,restart:true},{...slider(582,"Playback pitch",-24,24,.01,0," semitones"),restart:true},{id:580,label:"Cubic interpolation",value:0,toggle:true,restart:true},{id:194,label:"Loop",value:0,toggle:true,restart:true},...[
 slider(195,"Loop point A",0,1,.001,0),slider(196,"Loop point B",0,1,.001,1),slider(197,"Loop overlap fraction",0,.25,.001,0)].map(c=>({...c,restart:true})),{id:198,label:"Reverse playback",value:0,toggle:true,restart:true},{...slider(199,"Retrigger (0 restart, 1 ignore active, 2 toggle)",0,2,1,0),integer:true,restart:true}],
 "Stereo balance / bass mono":[slider(191,"Balance",-1,1,.01,0),slider(192,"Bass crossover",20,400,1,120," Hz"),slider(193,"Bass mono",0,1,.01,0)],
 "Noise gate / hold":[slider(185,"Threshold",.001,1,.001,.05),slider(186,"Hysteresis",0,.95,.01,.2),{...slider(187,"Hold",0,1,.001,.05," s"),restart:true},{...slider(188,"Attack",0,2,.001,.005," s"),restart:true},{...slider(189,"Release",0,2,.001,.1," s"),restart:true},slider(190,"Closed gain",0,1,.01,0)],
 "Multiband lookahead limiter":[slider(177,"Low crossover",20,800,1,250," Hz"),slider(178,"High crossover",1200,3200,1,2000," Hz"),...["Low","Mid","High","Output"].map((n,i)=>({...slider(179+i,n+" ceiling",.01,1,.01,i===3?.95:1),restart:true})),{...slider(183,"Release",0,2,.001,.08," s"),restart:true},{id:184,label:"Intersample peak estimate",value:1,toggle:true,restart:true}],
 "Linked stereo compressor":[...[
 slider(171,"Threshold",.001,1,.001,.5),slider(172,"Ratio",1,20,.1,4,"×"),slider(173,"Attack",0,2,.001,.01," s"),slider(174,"Release",0,2,.001,.1," s"),slider(175,"Makeup",0,4,.01,1,"×"),{id:176,label:"External sidechain (input 3)",value:0,toggle:true}].map(c=>({...c,restart:true}))],
 "Dispersive spring reverb":[slider(166,"Dispersion",0,.8,.01,.65),slider(167,"Feedback",0,.9,.01,.6),slider(168,"Damping",0,.95,.01,.15),slider(169,"Mix",0,1,.01,.35)],
 "Stereo network reverb":[{...slider(157,"Room size",.5,1.5,.01,1,"×"),restart:true},slider(158,"Early reflections",0,1,.01,0),slider(159,"Wall absorption",0,.95,.01,0),{...slider(160,"Decay",.1,30,.01,1.5," s"),restart:true},{...slider(161,"Damping",0,.99,.01,.2),restart:true},slider(162,"Mix",0,1,.01,.35),slider(163,"Diffusion",0,1,.01,0),slider(164,"Modulation depth",0,4,.01,0," ms"),slider(165,"Modulation rate",.03,2,.01,.17," Hz"),{id:170,label:"Freeze tail",value:0,toggle:true}],
 "Granular history":[{...slider(152,"Grain length",5,200,1,40," ms"),restart:true},slider(153,"Pitch",-12,12,.01,0," semitones"),slider(154,"Mix",0,1,.01,1),{...slider(155,"Overlap (0 two, 1 four, 2 eight)",0,2,1,0),integer:true,restart:true},{id:156,label:"Freeze history",value:0,toggle:true}],
 "Single-sideband frequency shifter":[slider(150,"Shift",-2000,2000,1,0," Hz"),slider(151,"Mix",0,1,.01,1)],
 "Stereo pitch shifter":[slider(147,"Pitch",-12,12,.01,0," semitones"),{...slider(148,"Window",20,80,1,50," ms"),restart:true},slider(149,"Mix",0,1,.01,1)],
 "Spectral freeze":[slider(145,"Release",10,1000,1,100," ms"),slider(146,"Mix",0,1,.01,1)],
 "Wow and flutter delay":[slider(139,"Base delay",5,20,.1,8," ms"),slider(140,"Wow rate",.1,2,.01,.6," Hz"),slider(141,"Wow depth",0,3,.01,.8," ms"),slider(142,"Flutter rate",2,20,.1,6," Hz"),slider(143,"Flutter depth",0,1,.01,.2," ms"),slider(144,"Mix",0,1,.01,1)],
 "Reverse-buffer echo":[{...slider(135,"Window",50,2000,1,250," ms"),restart:true},{...slider(136,"Edge fade",0,10,.1,5," ms"),restart:true},slider(137,"Feedback",-.9,.9,.01,0),slider(138,"Mix",0,1,.01,1)],
 "Multi-tap delay":[...[[125,.5],[250,.35],[375,.25],[500,.15]].flatMap(([ms,gain],i)=>[slider(120+i*2,"Tap "+(i+1)+" time",1,2000,.1,ms," ms"),slider(121+i*2,"Tap "+(i+1)+" level",-1,1,.01,gain)]),slider(128,"Mix",0,1,.01,1),slider(129,"Patch tempo",20,300,1,120," BPM"),{...slider(130,"Sync (0 free, 1 patch tempo, 2 transport)",0,2,1,0),integer:true,restart:true},...[2,4,5,6].map((n,i)=>({...slider(131+i,"Tap "+(i+1)+" division (0–10)",0,10,1,n),integer:true,restart:true}))],
 "Rotary stereo modulation":[slider(117,"Speed",.1,12,.01,2," Hz"),slider(118,"Depth",0,1,.01,.75),slider(119,"Mix",0,1,.01,1)],
 "Stereo cabinet filter":[slider(112,"Low cut",20,300,1,80," Hz"),slider(113,"High cut",1000,3200,1,2800," Hz"),slider(114,"Body frequency",100,800,1,180," Hz"),slider(115,"Body",0,1,.01,.25),slider(116,"Mix",0,1,.01,1)],
 "WAV impulse convolver":[slider(111,"Mix",0,1,.01,1)],
 "Amplifier tone stack":[slider(105,"Drive",.1,20,.1,2,"×"),slider(106,"Bass",0,2,.01,1,"×"),slider(107,"Mid",0,2,.01,1,"×"),slider(108,"Treble",0,2,.01,1,"×"),slider(109,"Level",0,2,.01,1,"×"),slider(110,"Mix",0,1,.01,1)],
 "Tape coloration":[slider(100,"Drive",.1,20,.1,2,"×"),slider(101,"Bias",-.3,.3,.01,0),slider(102,"Memory",0,1,.01,.2),slider(103,"Tone",0,1,.01,.75),slider(104,"Mix",0,1,.01,1)],
 "Transient shaper":[slider(95,"Attack",-1,1,.01,0),slider(96,"Tail",-1,1,.01,0),slider(97,"Mix",0,1,.01,1)],
 "Multiband dynamics":[slider(84,"Low crossover",20,800,1,250," Hz"),slider(85,"High crossover",1200,3200,1,2000," Hz"),...["Low","Mid","High"].flatMap((n,i)=>[{...slider(86+i*2,n+" threshold",.001,1,.001,.5),restart:true},{...slider(87+i*2,n+" ratio",1,20,.1,1),restart:true}]),slider(92,"Mix",0,1,.01,1),{...slider(93,"Attack",0,2,.001,.01," s"),restart:true},{...slider(94,"Release",0,2,.001,.1," s"),restart:true}],
 "Crossover band split":[slider(83,"Crossover",5,3200,1,1000," Hz")],
 "Formant filter":[{...slider(80,"Profile (0 open, 1 bright, 2 narrow, 3 round, 4 deep)",0,4,1,0),restart:true,integer:true},slider(81,"Shift",-1,1,.01,0," oct"),slider(82,"Mix",0,1,.01,1)],
 "Resonator bank":[...[440,660,880,1320].map((hz,i)=>slider(74+i,"Frequency "+(i+1),5,3500,1,hz," Hz")),slider(78,"Damping",0,1,.01,.5),slider(79,"Mix",0,1,.01,1)],
 "Parallel resonators":[slider(70,"A frequency",5,3500,1,440," Hz"),slider(71,"A Q",.5,12,.01,4),slider(72,"B frequency",5,3500,1,880," Hz"),slider(73,"B Q",.5,12,.01,4)],
 "Ladder filter":[slider(67,"Cutoff",5,3200,1,1000," Hz"),slider(68,"Feedback",0,3.5,.01,0),{...slider(69,"Mode (0 low, 1 band, 2 high)",0,2,1,0),integer:true,restart:true}],
 "CV rectifier":[{...slider(64,"Mode (0 full, 1 positive, 2 negative)",0,2,1,0),integer:true,restart:true}],
 "CV comparator":[slider(65,"Reference offset",-10,10,.01,0),slider(66,"Hysteresis",0,2,.01,0)],
 "Peak and RMS detector":[slider(62,"Peak release",1,1000,1,100," ms"),slider(63,"RMS smoothing",1,1000,1,50," ms")],
 "Transient detector":[slider(59,"Threshold",.005,1,.005,.1),slider(60,"Holdoff",0,1000,1,50," ms"),slider(61,"Pulse width",1,20,1,2," ms")],
 "ADSR envelope":[...adsrControls,...gateControls],
 "Dual ADSR envelope":[...adsrControls.map(c=>({...c,label:"A "+c.label})),...gateControls.map(c=>({...c,label:"A "+c.label})),...adsrControls.map(c=>({...c,id:c.id+6,label:"B "+c.label})),...gateControls.map(c=>({...c,id:c.id+2,label:"B "+c.label}))],
 "Multi-segment envelope":[...envelopeControls,...gateControls],
 "Random stepped voltage":randomControls,
 "Random smooth voltage":randomControls,
 "Random trigger":[...randomControls,slider(30,"Chance",0,1,.01,.5),slider(31,"Pulse width",1,20,1,2," ms")],
 "Soft waveshaper":[...shaper,{...slider(98,"Curve (0 tanh, 1 rational, 2 cubic, 3 arctan)",0,3,1,0),integer:true,restart:true}],
 "Wavefolder":shaper,
 "Asymmetric diode shaper":[...shaper,{...slider(99,"Asymmetry",-1,1,.01,.5),restart:true}],
 'Sine oscillator':[frequency,resetPhase],
 'Unison oscillator':[frequency,slider(22,'Voices',1,7,.1,3),slider(23,'Detune',0,100,1,12,' cents')],
 'Sub oscillator':[frequency,slider(20,'Octaves down',1,3,.01,1),resetPhase],
 'Additive oscillator':[frequency,slider(16,'Partials',1,16,.1,8),resetPhase],
 'Hard sync oscillator':[frequency],
 'Frequency modulation oscillator':[frequency,slider(13,'FM depth',0,2000,1,100,' Hz'),slider(422,'Signed Hz offset',-20000,20000,1,0,' Hz'),resetPhase],
 'Phase modulation oscillator':[frequency,slider(14,'Phase offset',-1,1,.01,0,' cycles'),slider(15,'PM depth',0,4,.01,.25,' cycles')],
 'Wavetable oscillator':[frequency,slider(12,'Wave morph',0,1,.01,0)],
 'Saw oscillator':[frequency],
 'Triangle oscillator':[frequency],
 'Pulse oscillator':[frequency,slider(1,'Pulse width',.01,.99,.01,.5)],
 'Gain / mute':[slider(2,'Gain',0,2,.01,1),{id:3,label:'Mute',value:0,toggle:true}],
 'Constant control':[slider(4,'Value',-10,10,.01,0)],
 'Stereo width':[slider(11,'Width',0,2,.01,1,'×')],
 'Mid/side matrix':[slider(24,'Mid gain',-2,2,.01,1,'×'),slider(25,'Side gain',-2,2,.01,1,'×'),slider(26,'Mid to side',-2,2,.01,0,'×'),slider(27,'Side to mid',-2,2,.01,0,'×')],
 'Voltage-controlled amplifier':[slider(5,'Level',0,2,.01,1)],
 'Low-pass filter':[cutoff,resonance],
 'Notch filter':[cutoff,resonance],
 'All-pass filter':[cutoff,resonance],
 'High-pass filter':[cutoff,resonance],
 'Band-pass filter':[cutoff,resonance],
 'Linear frequency sweep':[{...slider(8,'Start frequency',1,3500,1,20,' Hz'),restart:true},{...slider(9,'End frequency',1,3500,1,2000,' Hz'),restart:true},{...slider(10,'Duration',.02,10,.01,2,' s'),restart:true}],
};
export function controlsFor(name){return panels[name]??[];}
export function controlPanelNames(){return Object.keys(panels).sort();}
export function controlValue(node,control){return node.controls?.[control.id]??(control.id===0?node.hz:undefined)??control.value;}
export function applyNodeControls(dsp,id,node){
 if(node.hz!==undefined&&!dsp.patch_frequency(id,node.hz))throw Error('Invalid oscillator frequency');
 for(const [key,value] of Object.entries(node.controls??{})){
  const code=Number(key);
  if(!Number.isInteger(code)||String(code)!==key||!Number.isFinite(value)||!dsp.patch_control(id,code,value))throw Error('Invalid module control');
 }
}

// Pure step-bank edit; the rack's transactional history handles undo/redo.
export function editPatternBanks(node,action){
 if(!["copy","swap","clear"].includes(action))throw Error("Unknown bank edit");
 const next={...node.controls};
 const a=patternSteps();
 for(const c of a){
  const av=node.controls?.[c.id]??c.value,bv=node.controls?.[c.id+64]??c.value;
  if(action==="swap")next[c.id]=bv;
  next[c.id+64]=action==="clear"?c.value:av;
 }
 const al=node.controls?.[205]??8,bl=node.controls?.[266]??8;
 if(action==="swap")next[205]=bl;
 next[266]=action==="clear"?8:al;
 const ad=node.controls?.[700]??0,bd=node.controls?.[701]??0;if(action==="swap")next[700]=bd;next[701]=action==="clear"?0:ad;
 const ar=node.controls?.[702]??0,br=node.controls?.[703]??0;if(action==="swap")next[702]=br;next[703]=action==="clear"?0:ar;
 for(let i=0;i<8;i++){const a=node.controls?.[704+i]??0,b=node.controls?.[712+i]??0;if(action==="swap")next[704+i]=b;next[712+i]=action==="clear"?0:a;}
 return next;
}
