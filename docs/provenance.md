# Provenance

Every crate that contains logic derived from an upstream Apache-2.0 project is
listed here with the upstream module and the pinned commit it was derived from.
Pins are defined in [`reference/PINS.md`](../reference/PINS.md).

Apache-2.0 section 4 obligations this file helps discharge:

- derived files carry a notice of modification,
- upstream copyright and attribution notices are retained (see [`NOTICE`](../NOTICE)),
- the origin of each derived work is identifiable.

## Required header on derived files

Any Rust file whose logic was derived from upstream Java starts with:

```rust
// Derived from <upstream repo>/<path> at <commit SHA>.
// Original work Copyright <upstream copyright holder>, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: <one line on what changed>.
```

Generated code instead carries an `@generated` marker and names the generator
and the input StructureDefinition package; generated model code is **not** a
translation of upstream Java and is not listed as derived.

## Crate provenance

Status values: `generated` (produced by `frevo-codegen` from specification
artifacts), `derived` (logic ported from upstream source), `independent` (written
against the specification and the oracles, not from upstream source), `empty`
(Phase 0 placeholder).

| Crate | Status | Upstream repo | Upstream module(s) | Pinned SHA |
|---|---|---|---|---|
| `frevo-codegen` | independent | — | — | — |
| `frevo-model` | generated (`src/r4/`, by `frevo-codegen` from the `hl7.fhir.r4.core#4.0.1` package, archive SHA-256 `ebd7731df7d36b5b7d39d5fb6c9d77b44bb7fe5742f1a2e87f164738c3289d44`, content SHA-256 `8af9fe30008c2a02c351728c198759141b05482f91dee63475777aa23f06354c`, `crates/frevo-codegen/packages/PINS.md`); derived (`src/codec/{decode,built,nav,pretty}.rs`) | `hapi-fhir`; `org.hl7.fhir.core` | `hapi-fhir-base/.../parser/{ParserState,JsonParser,LenientErrorHandler,StrictErrorHandler,ParseLocation,IParserErrorHandler,BaseParser}.java`, `hapi-fhir-base/.../util/{FhirTerser,UrlUtil}.java`, `hapi-fhir-base/.../context/FhirContext.java` at `7ab4c7c7c49281496faa1b3c2498a652457669ae`; `org.hl7.fhir.r4/.../r4/formats/{JsonParser,JsonParserBase,JsonCreatorCanonical,JsonCreatorDirect}.java` at `73c432b5f43ddbce979978a760ec4aa81e929094` (HL7 BSD-3-Clause-style) | `7ab4c7c7c49281496faa1b3c2498a652457669ae`, `73c432b5f43ddbce979978a760ec4aa81e929094` |
| `frevo-path` | derived | `org.hl7.fhir.core` | `org.hl7.fhir.r4/.../r4/fhirpath/{FHIRLexer,ExpressionNode,FHIRPathEngine,FHIRPathConstant,TypeDetails}.java`, `org.hl7.fhir.r4/.../r4/model/{IdType,Base,BaseDateTimeType,TimeType}.java`, `org.hl7.fhir.r4/.../r4/terminologies/ValueSetCheckerSimple.java`, `org.hl7.fhir.utilities/.../{Utilities,SourceLocation}.java`, `org.hl7.fhir.utilities/.../exceptions/PathEngineException.java`, `org.hl7.fhir.r4/.../r4/model/{Narrative,XhtmlType}.java`, `org.hl7.fhir.utilities/.../xhtml/{XhtmlParser,XhtmlComposer,XhtmlNode}.java`; `hapi-fhir` `hapi-fhir-base/.../model/primitive/XhtmlDt.java` and `hapi-fhir-structures-r4/.../hapi/fluentpath/FhirPathR4.java` at `7ab4c7c7c49281496faa1b3c2498a652457669ae`; `Ucum-java` `src/main/java/org/fhir/ucum/{Decimal,Utilities,Lexer,ExpressionParser,Converter,Canonical,ExpressionComposer,UcumEssenceService,UcumModel}.java`, `.../ucum/definitions/XmlDefinitionsParser.java`, `.../ucum/utils/XmlUtils.java`, `.../ucum/special/{Registry,HoldingHandler,CelsiusHandler,FahrenheitHandler}.java` at `db9d22ade3f0f4a667b45817b85a9ac4534e4224` (BSD-3-Clause) | `73c432b5f43ddbce979978a760ec4aa81e929094` |
| `frevo-convert` | empty | — | — | — |
| `frevo-package` | empty | — | — | — |
| `frevo-validator` | empty | — | — | — |
| `frevo-terminology` | empty | — | — | — |
| `frevo-store` | empty | — | — | — |
| `frevo-search` | empty | — | — | — |
| `frevo-jobs` | empty | — | — | — |
| `frevo-subscription` | empty | — | — | — |
| `frevo-mdm` | empty | — | — | — |
| `frevo-cql` | empty | — | — | — |
| `frevo-cr` | empty | — | — | — |
| `frevo-ips` | empty | — | — | — |
| `frevo-graphql` | empty | — | — | — |
| `frevo-hfql` | empty | — | — | — |
| `frevo-narrative` | empty | — | — | — |
| `frevo-openapi` | empty | — | — | — |
| `frevo-mcp` | empty | — | — | — |
| `frevo-config` | derived (`src/origin.rs`, `src/properties.rs`, `src/yaml/{source,error,events,resolve,compose,construct,number,flatten}.rs`, `src/name.rs`, `src/sources/{mod,args,mapped,json}.rs`, `src/config_data/{mod,bind,error,location,profiles,resolver,resource}.rs`, `src/placeholder/{mod,parser,random}.rs`, `src/convert/{mod,number,duration}.rs`, `src/descriptor/{app_properties,cds_hooks,cr,clinical_reasoning,cql_translator,package_installation_spec,elasticsearch}.rs`, `src/binder/{mod,error}.rs`, `src/startup/{mod,conditions}.rs`, `src/failure/mod.rs`); copied unmodified (`packaged/{application,application-cds,application-elastic}.yaml`, byte-identical to `WEB-INF/classes/` of the pinned image, which carries `hapi-fhir-jpaserver-starter` `src/main/resources/` after Maven resource filtering, config.source.001); independent (`src/value.rs`, `src/java_text.rs`, written from the `Double.toString` and `Date.toString` Javadoc; `src/exception.rs`; `src/sources/jvm.rs` and `src/sources/java_hash.rs`, written from measurements of the pinned image's JVM, no JDK code; `src/descriptor.rs`; `src/binder/value.rs`; `src/convert/testdata/ConvProbe.java`, the probe that recorded `src/convert/testdata/spring-conversions-3.5.14.tsv`) | `snakeyaml`; `spring-boot`; `spring-framework`; `hapi-fhir-jpaserver-starter` (the packaged files, `AppProperties`, `CdsHooksProperties`, the `cr/` properties classes); `hapi-fhir` (`PackageInstallationSpec`); `clinical-reasoning` (`TerminologyServerClientSettings`, `RetrieveSettings`, `TerminologySettings`); `clinical_quality_language` (three translator enums); `jackson-core` and `jackson-databind` 2.21.6 (pinned in `reference/PINS.md`) | SnakeYAML `src/main/java/org/yaml/snakeyaml/{reader/StreamReader,reader/UnicodeReader,reader/ReaderException,error/Mark,error/MarkedYAMLException,scanner/ScannerImpl,parser/ParserImpl,tokens/Token,composer/Composer,resolver/Resolver,constructor/BaseConstructor,constructor/SafeConstructor,constructor/DuplicateKeyException}.java` at `558c81a4893726c3c03f5c433fed69e79001899e` (tag `snakeyaml-2.4`); Spring Boot `spring-boot-project/spring-boot/src/main/java/org/springframework/boot/env/OriginTrackedYamlLoader.java` (`OriginTrackingConstructor`, `KeyScalarNode`, `NoTimestampResolver`), `.../boot/env/OriginTrackedPropertiesLoader.java`, `.../boot/env/PropertiesPropertySourceLoader.java` and `.../boot/origin/TextResourceOrigin.java` at `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4` (tag `v3.5.14`); Spring Framework `spring-beans/src/main/java/org/springframework/beans/factory/config/YamlProcessor.java` (`process`, `asMap`, `buildFlattenedMap`) at `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522` (tag `v6.2.19`); for task 10, Spring Boot `.../boot/origin/{PropertySourceOrigin,SystemEnvironmentOrigin}.java`, `.../boot/context/properties/source/{ConfigurationPropertyName,SpringConfigurationPropertySource,SpringIterableConfigurationPropertySource,DefaultPropertyMapper,SystemEnvironmentPropertyMapper,PropertyMapper,ConfigurationPropertyState}.java`, `.../boot/SpringApplication.java` (`configurePropertySources`), `.../boot/env/{SpringApplicationJsonEnvironmentPostProcessor,SystemEnvironmentPropertySourceEnvironmentPostProcessor}.java` and `.../boot/json/{JacksonJsonParser,AbstractJsonParser}.java` at `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`; Spring Framework `spring-core/src/main/java/org/springframework/core/env/{SimpleCommandLineArgsParser,CommandLineArgs,CommandLinePropertySource,SimpleCommandLinePropertySource,PropertySource,MapPropertySource,SystemEnvironmentPropertySource,StandardEnvironment}.java` at `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522`; jackson-core 2.21.6 `src/main/java/com/fasterxml/jackson/core/{json/ReaderBasedJsonParser,base/ParserBase,base/ParserMinimalBase,JsonLocation,StreamReadConstraints}.java` and jackson-databind 2.21.6 `src/main/java/com/fasterxml/jackson/databind/deser/std/{MapDeserializer,StdDeserializer,UntypedObjectDeserializerNR}.java` (Maven Central sources jars of the versions in the image's `WEB-INF/lib`); for task 11, Spring Boot `.../boot/context/config/{ConfigDataEnvironment,ConfigDataEnvironmentContributors,ConfigDataEnvironmentContributor,ConfigDataImporter,ConfigDataProperties,ConfigDataLocationBindHandler,ConfigDataNotFoundAction,ConfigDataNotFoundFailureAnalyzer,ConfigDataLocationNotFoundException,ConfigDataResourceNotFoundException,InactiveConfigDataAccessException,InvalidConfigDataPropertyException,ConfigDataLocation,FileExtensionHint,ConfigDataLocationResolvers,StandardConfigDataLocationResolver,StandardConfigDataReference,StandardConfigDataResource,StandardConfigDataLoader,LocationResourceLoader,SystemEnvironmentConfigDataLocationResolver,SystemEnvironmentConfigDataLoader,SystemEnvironmentConfigDataResource,ConfigTreeConfigDataLocationResolver,ConfigDataResolutionResult,Profiles,ConfigDataActivationContext}.java`, `.../boot/context/properties/bind/{Binder,IndexedElementsBinder,ArrayBinder,CollectionBinder}.java`, `.../boot/convert/{DelimitedStringToArrayConverter,DelimitedStringToCollectionConverter,LenientObjectToEnumConverterFactory}.java` and `.../boot/env/{PropertiesPropertySourceLoader,YamlPropertySourceLoader}.java` at `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`; Spring Framework `spring-core/src/main/java/org/springframework/core/io/{DefaultResourceLoader,ClassPathResource,UrlResource,FileUrlResource,FileSystemResource}.java` and `.../util/{StringUtils,ResourceUtils}.java` at `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522`; for task 12, Spring Boot `.../boot/context/config/ProfilesValidator.java` and `.../boot/cloud/CloudPlatform.java` at `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`, and Spring Framework `spring-core/src/main/java/org/springframework/core/env/{ProfilesParser,Profiles,AbstractEnvironment}.java` (`doGetActiveProfiles`, `doGetDefaultProfiles`, `validateProfile`) and `.../util/StringUtils.java` (`trimAllWhitespace`) at `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522`; for task 13, Spring Boot `.../boot/context/properties/bind/{PropertySourcesPlaceholdersResolver,PlaceholdersResolver}.java`, `.../boot/context/properties/source/{ConfigurationPropertySourcesPropertySource,ConfigurationPropertySourcesPropertyResolver}.java`, `.../boot/context/config/ConfigDataEnvironmentContributorPlaceholdersResolver.java` and `.../boot/env/RandomValuePropertySource.java` at `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`, and Spring Framework `spring-core/src/main/java/org/springframework/util/{PlaceholderParser,PlaceholderResolutionException,PropertyPlaceholderHelper,SystemPropertyUtils}.java` and `.../core/env/{AbstractPropertyResolver,PropertySourcesPropertyResolver}.java` at `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522`; for task 14, Spring Boot `.../boot/context/properties/bind/BindConverter.java`, `.../boot/convert/{ApplicationConversionService,LenientObjectToEnumConverterFactory,DelimitedStringToCollectionConverter,DelimitedStringToArrayConverter,DurationStyle,StringToDurationConverter,NumberToDurationConverter}.java` and `.../boot/diagnostics/analyzer/BindFailureAnalyzer.java` at `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`, and Spring Framework `spring-core/src/main/java/org/springframework/core/convert/support/{GenericConversionService,DefaultConversionService,StringToBooleanConverter,StringToNumberConverterFactory,NumberToNumberConverterFactory,IntegerToEnumConverterFactory,ObjectToObjectConverter,FallbackObjectToStringConverter,ArrayToObjectConverter,CollectionToObjectConverter,ObjectToCollectionConverter}.java` and `.../util/NumberUtils.java` at `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522` (the JDK's `Integer`, `Long` and `Byte` parse and decode methods, `Character.digit` and `java.time.Duration` written from their specifications and a recording on JDK 21, no JDK code); for task 15, starter `src/main/java/ca/uhn/fhir/jpa/starter/AppProperties.java` at `377e6eba316920082e6a90551b488e4599a71eb8`, restated as descriptor tables; for task 16, starter `src/main/java/ca/uhn/fhir/jpa/starter/cdshooks/CdsHooksProperties.java` and `.../starter/cr/{CrProperties,CareGapsProperties,CqlProperties,CqlCompilerProperties,CqlRuntimeProperties,CqlTerminologyProperties,CqlData}.java` at `377e6eba316920082e6a90551b488e4599a71eb8`, hapi-fhir `hapi-fhir-storage/src/main/java/ca/uhn/fhir/jpa/packages/PackageInstallationSpec.java` at `7ab4c7c7c49281496faa1b3c2498a652457669ae`, clinical-reasoning `cqf-fhir-utility/src/main/java/org/opencds/cqf/fhir/utility/client/TerminologyServerClientSettings.java` and `cqf-fhir-cql/src/main/java/org/opencds/cqf/fhir/cql/engine/{retrieve/RetrieveSettings,terminology/TerminologySettings}.kt` at `ccba474a2fba73329353b41d270f9d0001d6cb52`, clinical_quality_language `cql-to-elm/src/commonMain/kotlin/org/cqframework/cql/cql2elm/{CqlCompilerException,LibraryBuilder,CqlTranslator}.kt` (enum constants only) at `c41c21f5616a0da82d49e32a9cc3a5b3ca299bc2`, and Spring Boot `spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/elasticsearch/ElasticsearchProperties.java` at `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`, all restated as descriptor tables; for task 17, Spring Boot `.../boot/context/properties/bind/{Binder,JavaBeanBinder,AggregateBinder,IndexedElementsBinder,CollectionBinder,ArrayBinder,MapBinder,BindException,Bindable,UnboundConfigurationPropertiesException}.java`, `.../boot/context/properties/bind/handler/IgnoreTopLevelConverterNotFoundBindHandler.java`, `.../boot/context/properties/ConfigurationPropertiesBinder.java` (`getBindHandler`, `ConfigurationPropertiesBindHandler`) and `.../boot/diagnostics/analyzer/{BindFailureAnalyzer,UnboundConfigurationPropertyFailureAnalyzer}.java` at `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`; for task 18, starter `src/main/java/ca/uhn/fhir/jpa/starter/{Application,AppProperties}.java`, `.../starter/annotations/{OnCorsPresent,OnDSTU2Condition,OnDSTU3Condition,OnEitherVersion,OnImplementationGuidesPresent,OnR4Condition,OnR4BCondition,OnR5Condition}.java`, `.../starter/cdshooks/{CdsHooksConfigCondition,StarterCdsHooksConfig}.java`, `.../starter/common/{FhirServerConfigCommon,FhirServerConfigDstu2,FhirServerConfigDstu3,FhirServerConfigR4,FhirServerConfigR4B,FhirServerConfigR5,FhirTesterConfig,FhirTesterConfigCondition,OnPartitionModeEnabled,PartitionModeConfigurer,StarterJpaConfig}.java`, `.../starter/common/validation/{OnRemoteTerminologyPresent,RepositoryValidationInterceptorFactoryDstu3,RepositoryValidationInterceptorFactoryR4,RepositoryValidationInterceptorFactoryR4B,RepositoryValidationInterceptorFactoryR5}.java`, `.../starter/cr/{CrConfigCondition,CrCommonConfig,StarterCrDstu3Config,StarterCrR4Config}.java`, `.../starter/elastic/{ElasticConfigCondition,ElasticsearchBootSvcImpl,ElasticsearchConfig}.java`, `.../starter/ig/{ImplementationGuideR4OperationProvider,ImplementationGuideR5OperationProvider}.java`, `.../starter/{ips/StarterIpsConfig,mcp/McpServerConfig,mdm/MdmConfig,terminology/TerminologyConfig}.java`, `.../starter/web/{CustomContentFilesConfigurer,WebAppFilesConfigurer}.java` and `.../starter/util/EnvironmentHelper.java` at `377e6eba316920082e6a90551b488e4599a71eb8`, hapi-fhir `hapi-fhir-base/src/main/java/ca/uhn/fhir/context/FhirVersionEnum.java` (`forVersionString`) and `hapi-fhir-jpa/src/main/java/ca/uhn/fhir/jpa/sched/BaseSchedulerServiceImpl.java` (`isSchedulingDisabledForUnitTests`) at `7ab4c7c7c49281496faa1b3c2498a652457669ae`, Spring Boot `spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/condition/{OnPropertyCondition,SpringBootCondition}.java`, `.../autoconfigure/logging/ConditionEvaluationReportLogger.java` and `spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/properties/source/ConfigurationPropertySourcesPropertyResolver.java` (`containsProperty`) at `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`, and Spring Framework `spring-context/src/main/java/org/springframework/context/annotation/{ClassPathScanningCandidateComponentProvider,ComponentScanAnnotationParser,ConfigurationClassParser,ConditionEvaluator}.java` and `spring-core/src/main/java/org/springframework/core/env/AbstractPropertyResolver.java` (`resolvePlaceholders`) at `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522`; for task 19, Spring Boot `spring-boot-project/spring-boot/src/main/java/org/springframework/boot/SpringApplication.java` (`reportFailure`), `.../boot/diagnostics/LoggingFailureAnalysisReporter.java`, `.../boot/logging/{LoggingSystemProperties,LoggingSystemProperty}.java`, `.../boot/logging/logback/{EnclosedInSquareBracketsConverter,ExtendedWhitespaceThrowableProxyConverter}.java`, `spring-boot-project/spring-boot/src/main/resources/org/springframework/boot/logging/logback/defaults.xml` (`CONSOLE_LOG_PATTERN`), `spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/logging/ConditionEvaluationReportLogger.java` (`logMessage`) and `.../boot/diagnostics/analyzer/BindFailureAnalyzer.java` (for `InvalidValue::analysis` in `src/config_data/error.rs`) at `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`, and Spring Framework `spring-context/src/main/java/org/springframework/context/support/AbstractApplicationContext.java` (`refresh`), `spring-core/src/main/java/org/springframework/core/convert/ConversionFailedException.java`, `spring-core/src/main/java/org/springframework/util/{ObjectUtils,StringUtils}.java` (`nullSafeConciseToString`, `truncate`) and `spring-core/src/main/java/org/springframework/core/env/PropertySourcesPropertyResolver.java` (`getProperty` with `ignoreUnresolvableNestedPlaceholders`, `src/placeholder/mod.rs`) at `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522`; starter `src/main/resources/{application,application-cds,application-elastic}.yaml` at `377e6eba316920082e6a90551b488e4599a71eb8` | `558c81a4893726c3c03f5c433fed69e79001899e`, `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`, `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522`, `377e6eba316920082e6a90551b488e4599a71eb8`, `7ab4c7c7c49281496faa1b3c2498a652457669ae`, `ccba474a2fba73329353b41d270f9d0001d6cb52`, `c41c21f5616a0da82d49e32a9cc3a5b3ca299bc2`, `2443bf1164ef8deac09c0942ac04eac1f31ca85d` (`jackson-core-2.21.6`), `5cf4246e1be4a579dbb64c83ef06a961381ca1a2` (`jackson-databind-2.21.6`) |
| `frevo-server` | derived (`src/{accesslog,address,capability,cors,error,listen,negotiate,pipeline,respond,route}.rs`, `src/capability/cache.rs`, `src/cors/uri.rs`, `src/params/{mod,decode}.rs`, `src/start/{mod,application,convert,lifecycle,report,server_properties,wiring}.rs`); independent (`src/lib.rs`; `src/main.rs`, the process glue; `src/backtrack.rs` and `src/params/{form,gzip,java_map}.rs`, written from recorded behaviour and documentation, no JDK or Spring code, one row each under "Independent `frevo-server` files" below; the unit tests `src/**/tests.rs` and `tests/**`) | `hapi-fhir`; `hapi-fhir-jpaserver-starter`; `spring-boot`; `spring-framework`; `org.hl7.fhir.core` (`IdType`, `src/accesslog.rs` only) | one row per file under "Derived `frevo-server` files" below | `7ab4c7c7c49281496faa1b3c2498a652457669ae`, `377e6eba316920082e6a90551b488e4599a71eb8`, `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`, `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522`, `73c432b5f43ddbce979978a760ec4aa81e929094` |

`frevo-path`'s front end — `src/syntax/{lexer,literal,parser,ast,error,source}.rs`
— is the first derived code in the repository, and its evaluator core —
`src/eval/{mod,navigate}.rs`, from `FHIRPathEngine.java`'s `execute`,
`getChildrenByName`, `filterIdType`, `funcItem`, `funcChildren` and
`funcDescendants` and from `IdType.java`'s `setValue` — the second. Its
collection predicates and subsetting — `src/eval/{collection,equality,filter}.rs`
(`funcWhere`, `funcSelect`, `funcRepeat`, `funcOfType`, `isKnownType`,
`funcSingle`, `funcFirst`, `funcLast`, `funcTail`, `funcSkip`, `funcTake`,
`funcIntersect`, `funcExclude`), and combining and membership —
`src/eval/combine.rs` (`opUnion`, `funcUnion`, `funcCombine`, `opIn`,
`opContains`, `doContains`) — and the predicates from
`FHIRPathEngine.java`'s `funcEmpty`, `funcExists`, `funcNot`, `funcAll`, the
four boolean folds, `funcSubsetOf`, `funcSupersetOf`, `funcIsDistinct`,
`funcDistinct`, `funcCount`, `asBool`, `doEquals`, `opEquals` and
`opNotEquals`, from `Base.java`'s `compareDeep` and `isEmpty`, and from
`ca.uhn.fhir.util.ElementUtil.isEmpty` in `hapi-fhir` at
`7ab4c7c7c49281496faa1b3c2498a652457669ae` — extend it. Its static
check pass — `src/check/{mod,pass,signature,types}.rs`, from
`FHIRPathEngine.java`'s `check`, `checkOnTypes`, `executeType`,
`operateTypes`, `resolveConstantType`, `evaluateFunctionType`,
`checkParamTypes`, the `checkContext*` family and `getChildTypesByName`, and
from `TypeDetails.java` — the third. Equality, equivalence and ordered
comparison — `src/eval/{equality,compare,operand,temporal}.rs`
(`opEquivalent`, `opNotEquivalent`, `doEquivalent`, `qtyEqual`,
`qtyEquivalent`, `opLessThan`, `opGreater`, `opLessOrEqual`,
`opGreaterOrEqual`, `compareDateTimeElements`, `compareTimeElements`,
`funcHasValue`, `funcComparable` (its branches that need no UCUM service),
`FHIR_TYPES_STRING`, `Base.java`'s `hasType` and
`isPrimitive`, `BaseDateTimeType.java`'s `equalsUsingFhirPathRules`,
`compareTimes` and `getHighEdge`, `TimeType.java`'s field readers, and
`Utilities.java`'s `equivalent` and `equivalentNumber`) — extend the first
two, and boolean logic — `src/eval/logic.rs` (`preOperate`, `opAnd`,
`opOr`, `opXor`, `opImplies`, `isBoolean`, `funcIif`) — extends the same,
and arithmetic — `src/eval/arith.rs` (`opPlus`, `opMinus`, `opTimes`,
`opDivideBy`, `opDiv`, `opMod`, `opConcatenate`) — extends it again, with
the decimal arithmetic of `/`, `div` and `mod` in `src/eval/ucum_decimal.rs`,
a port of `Ucum-java`'s `org.fhir.ucum.Decimal` (`Decimal(String)`,
`setValueDecimal`, `setValueScientific`, `asDecimal`, `trunc`, `subtract`,
`doAdd`, `doSubtract`, `multiply`, `divide`, `divInt`, `modulo` and their
string helpers) and `Utilities` (`isDecimal`, `isInteger`, `noString`,
`padLeft`) at `db9d22ade3f0f4a667b45817b85a9ac4534e4224` (tag `1.0.10`),
under the BSD 3-Clause notice the file and `NOTICE` reproduce, and the
UCUM unit algebra over it — `src/eval/ucum.rs` (`XmlDefinitionsParser`'s
`parse`, `parseUnit`, `parseValue`, `parseBaseUnit` and `parsePrefix`,
`XmlUtils`' DOM helpers and `UcumModel.getUnit`) and
`src/eval/ucum_algebra.rs` (`Lexer`, `ExpressionParser`, `Converter`,
`Canonical`, `ExpressionComposer.compose(Canonical, false)`, the
`special/Registry` handlers, and `UcumEssenceService`'s
`getCanonicalForm`, `getCanonicalUnits`, `multiply`, `divideBy` and
`isComparable`), at the same SHA and under the same notice, with the
engine's side of the service in `src/eval/quantity.rs`
(`qtyToCanonicalPair`, `qtyToCanonicalDecimal`, `pairToQty` and
`qtyToPair` of `FHIRPathEngine.java`, at `73c432b5`, ADR 0006), and
date arithmetic and the clock — `src/eval/temporal.rs` (`dateAdd`,
`funcToday`, `funcNow`, and `BaseDateTimeType.java`'s `add`, `copy`
precision check and string rendering), and the math functions —
`src/eval/mathfn.rs` (`funcAbs`, `funcCeiling`, `funcFloor`, `funcRound`,
`funcTruncate`, `funcSqrt`, `funcExp`, `funcLn`, `funcLog`, `funcPower` and
`DecimalType(double)`), and the base string functions — `src/eval/strfn.rs`
(`funcUpper`, `funcLower`, `funcToChars`, `funcIndexOf`, `funcSubstring`,
`funcStartsWith`, `funcEndsWith`, `funcContains`, `funcLength`), and the
regular-expression functions — `src/eval/strregex.rs` (`funcMatches`,
`funcMatchesFull`, `funcReplaceMatches`; the `regex` crate stands in for
`java.util.regex`, ADR 0005), and the
string functions that need no regular-expression engine —
`src/eval/strext.rs` (`funcReplace`, `funcTrim`, `funcSplit`, `funcJoin`,
`funcEncode`, `funcDecode`, `funcEscape`, `funcUnescape`, `bytesToHex`,
`hexStringToByteArray`, and `Utilities.java`'s `escapeXml`, `unescapeXml`,
`escapeJson`, `unescapeJson`, `simpleSplit`, `URLEncode`, `URLDecode` and
`isWhitespace`, `CommaSeparatedStringBuilder.java` and
`MarkDownProcessor.java`'s markdown escaping), and type
conversion — `src/eval/convert.rs` (`funcToInteger`, `funcToDecimal`,
`funcToString`, `funcToBoolean`, `funcToQuantity`, `funcToDateTime`,
`funcToTime`, the `funcIsX` family, `parseQuantityString`, and
`Utilities.java`'s `isInteger`, `isDecimal` and `checkDecimal` and
`RegexConstants.java`'s `DATE_TIME_REGEX`), and the type operators and
reflection — `src/eval/types.rs` (`executeTypeName`, `opIs`, `opAs`,
`compareTypeNames`, `isKnownType`, `funcIs`, `funcAs`, `funcType` and
`FHIRPathUtilityClasses.ClassTypeInfo`), the environment variables —
`src/eval/env.rs` (`resolveConstant` in both forms, `isSystemVariable`, the
name-step overload of `execute` with its two implicit host-service lookups,
`funcDefineVariable` and `ExecutionContext.setDefinedVariable`), the utility
functions — `src/eval/utility.rs` (`log`, `hasLog`, `takeLog`, `funcTrace`,
`funcCheck`, `funcAggregate`, `funcExtension`, `funcSort`,
`FHIRPathBaseSorter` and `convertToBoolean`), the boundary functions —
`src/eval/boundary.rs` (`funcLowBoundary`, `funcHighBoundary`,
`funcPrecision`, `Utilities.java`'s `lowBoundaryForDecimal`,
`highBoundaryForDecimal`, `applyPrecision`, `minusOne`, `isZero` and
`getDecimalPrecision`, and `DateTimeUtil.java`'s `lowBoundaryForDate`,
`highBoundaryForDate`, `lowBoundaryForTime`, `highBoundaryForTime`,
`applyDatePrecision`, `applyTimePrecision`, `splitTimezone`,
`getDatePrecision`, `getTimePrecision` and `dayCount`), the host-service
functions — `src/eval/hostfn.rs` (`funcConformsTo`, `funcMemberOf`,
`opMemberOf`, `funcResolve`, `makeIdentifier` and the `Custom` arm of
`evaluateFunction`, with the check pass's `Custom` arm of
`evaluateFunctionType` in `src/check/pass.rs`), the in-memory code
validation behind `memberOf` — `src/eval/terminology.rs` (the
include/exclude loop, `findCodeInConcept` and `checkExpansion` of
`org.hl7.fhir.r4/.../r4/terminologies/ValueSetCheckerSimple.java`), the
ordered comparison's in-place Zulu rewrite of a `dateTime` operand —
`src/eval/rewrite.rs` (`compareDateTimeElements`' `setTimeZoneZulu(true)`, and
`BaseDateTimeType.java`'s `setTimeZoneZulu` and `encode`, kept as a
per-evaluation overlay rather than a write to the input, reaching the items
each step returns, and for a `@` literal keyed by an occurrence number standing
for the new object `resolveConstant`/`processDateConstant` build per node
evaluation) — and the
server-facing host service, `src/seam/server.rs`, from `hapi-fhir`'s
`FhirPathR4.setEvaluationContext` at `7ab4c7c7c49281496faa1b3c2498a652457669ae`,
and the choice between HAPI's two FHIRPath workers — `src/eval/worker.rs`
(`HapiWorkerContext.getUcumService` at `:371-374` of `hapi-fhir`'s
`hapi-fhir-structures-r4/.../hapi/ctx/HapiWorkerContext.java`, at the same
`hapi-fhir` SHA, and the nine `worker.getUcumService()` call sites of
`FHIRPathEngine.java`; modified: a value fixed when an evaluator is built,
and a throw that names the Java class it stands for),
and the narrative's recomposition for `Narrative.div` —
`src/eval/{xhtml,xhtml_entities}.rs` and the `div` arms of
`src/eval/navigate.rs` (`XhtmlNode.setValueAsString`, the default
`XhtmlParser` path it reaches, with `DEFINED_ENTITIES` and the
`parseLiteral` fallback names transcribed into one sorted table, the XML-mode
non-pretty `XhtmlComposer`, `Narrative.getProperty` and `listChildren`,
`XhtmlType`, and `hapi-fhir`'s `XhtmlDt.setValueAsString` and
`preprocessXhtmlNamespaceDeclaration` at the same `hapi-fhir` SHA). The
`org.hl7.fhir.utilities` `xhtml` sources and the R4 model sources carry
HL7's BSD-style licence rather than Apache-2.0; `xhtml.rs` and
`xhtml_entities.rs` reproduce that notice in full.
Each file
carries the required header naming the upstream path, the pinned SHA and what
was modified. Every
other row is updated by the change that first ports into that crate;
`openspec-guard` checks that a crate whose sources gained a provenance header
also gained a row here.

`frevo-model`'s generated tables (`src/r4/`) are not derived, as above. Its
hand-written codec has two derived files. `src/codec/decode.rs` re-implements
the lenient and strict decode behaviour of `hapi-fhir`'s parser at
`7ab4c7c7c49281496faa1b3c2498a652457669ae`: `ParserState`'s
`PrimitiveState.attributeValue`, `enteringNewElement`,
`ContainedResourcesStateHl7Org.wereBack` and `weaveContainedResources`;
`JsonParser`'s `parseChildren` branches, its `resourceType` check and the
not-contained guard in `encodeResourceToJsonStreamWriter`; the fatal-condition
rule and message texts of `LenientErrorHandler`; the `Msg.code`s and message
texts of `StrictErrorHandler`; `ParseLocation.toString`; the condition set of
`IParserErrorHandler`; the default handler in `FhirContext`; the encode-side
check in `BaseParser`'s `determineReferenceText` and
`isValidInternalReference` and `FhirTerser`'s
`ContainedResources.referenceMatchesAContainedResource`; and
`UrlUtil.sanitizeUrlPart` and `isNeedsSanitization`, transcribed. It also
derives, by owner decision of 2026-11-21, from `org.hl7.fhir.core`'s
`org.hl7.fhir.r4.formats.JsonParser` (with `JsonParserBase` and
`JsonCreatorCanonical`) at `73c432b5f43ddbce979978a760ec4aa81e929094` too:
the decoded shape (`resourceType` dispatch, choice property names,
`contained`, the `_field` sibling, the composed element order) and the
canonical form. Those sources carry HL7's BSD-3-Clause-style notice, which
`NOTICE` reproduces; the same derivation is recorded in `src/codec/nav.rs`
(reading an element from the JSON form) and `src/codec/pretty.rs` (the
indented layout of `JsonCreatorDirect`), and in `src/codec/built.rs`'s
element-order serialisation. From `hapi-fhir`, `src/codec/built.rs` derives
only its encode-side `#` reference check, from the same `BaseParser`, `FhirTerser` (`containResources` included)
and `JsonParser` sources. All of these `hapi-fhir-base` sources are Apache-2.0,
Copyright (C) 2014 - 2026 Smile CDR, Inc., which the existing HAPI FHIR
section of `NOTICE` already covers. The other
codec files (`doc`, `mod`, `nav`, `path`, `pretty`, `scan`, `stored`,
`tables`, `provisional_r4`) are independent: they cite HAPI only for a
`Msg.code` or a layout convention they match, not for logic they port.

## Derived `frevo-config` files

One row per file ported from the starter, `hapi-fhir` or `clinical-reasoning`, and
per packaged YAML file (`add-config-application-yaml`, task 24). The crate row above
also lists the Spring, SnakeYAML, Jackson and CQL sources.

| File | Upstream path | Pinned SHA | Notes |
|---|---|---|---|
| `crates/frevo-config/src/descriptor/app_properties.rs` | `hapifhir/hapi-fhir-jpaserver-starter` `src/main/java/ca/uhn/fhir/jpa/starter/AppProperties.java` | `377e6eba316920082e6a90551b488e4599a71eb8` | restated as descriptor tables |
| `crates/frevo-config/src/descriptor/cds_hooks.rs` | `hapifhir/hapi-fhir-jpaserver-starter` `src/main/java/ca/uhn/fhir/jpa/starter/cdshooks/CdsHooksProperties.java` | `377e6eba316920082e6a90551b488e4599a71eb8` | restated as a descriptor table |
| `crates/frevo-config/src/descriptor/cr.rs` | `hapifhir/hapi-fhir-jpaserver-starter` `src/main/java/ca/uhn/fhir/jpa/starter/cr/{CrProperties,CareGapsProperties,CqlProperties,CqlCompilerProperties,CqlRuntimeProperties,CqlTerminologyProperties,CqlData}.java` | `377e6eba316920082e6a90551b488e4599a71eb8` | restated as descriptor tables |
| `crates/frevo-config/src/startup/mod.rs` | `hapifhir/hapi-fhir-jpaserver-starter` `src/main/java/ca/uhn/fhir/jpa/starter/` (the files listed in the file's header) and `hapifhir/hapi-fhir` `hapi-fhir-jpa/src/main/java/ca/uhn/fhir/jpa/sched/BaseSchedulerServiceImpl.java` | `377e6eba316920082e6a90551b488e4599a71eb8` (starter), `7ab4c7c7c49281496faa1b3c2498a652457669ae` (`hapi-fhir`) | configuration reads and binds only; also derives from Spring (crate row) |
| `crates/frevo-config/src/startup/conditions.rs` | `hapifhir/hapi-fhir-jpaserver-starter` `src/main/java/ca/uhn/fhir/jpa/starter/{annotations/{OnDSTU2Condition,OnDSTU3Condition,OnR4Condition,OnR4BCondition,OnR5Condition},util/EnvironmentHelper}.java` and `hapifhir/hapi-fhir` `hapi-fhir-base/src/main/java/ca/uhn/fhir/context/FhirVersionEnum.java` | `377e6eba316920082e6a90551b488e4599a71eb8` (starter), `7ab4c7c7c49281496faa1b3c2498a652457669ae` (`hapi-fhir`) | gates as pure functions; also derives from Spring (crate row) |
| `crates/frevo-config/src/descriptor/package_installation_spec.rs` | `hapifhir/hapi-fhir` `hapi-fhir-storage/src/main/java/ca/uhn/fhir/jpa/packages/PackageInstallationSpec.java` | `7ab4c7c7c49281496faa1b3c2498a652457669ae` | restated as a descriptor table |
| `crates/frevo-config/src/descriptor/clinical_reasoning.rs` | `cqframework/clinical-reasoning` `cqf-fhir-utility/src/main/java/org/opencds/cqf/fhir/utility/client/TerminologyServerClientSettings.java`, `cqf-fhir-cql/src/main/java/org/opencds/cqf/fhir/cql/engine/{retrieve/RetrieveSettings,terminology/TerminologySettings}.kt` | `ccba474a2fba73329353b41d270f9d0001d6cb52` | restated as descriptor tables and enum lists |
| `crates/frevo-config/packaged/application.yaml` | `hapifhir/hapi-fhir-jpaserver-starter` `src/main/resources/application.yaml` | `377e6eba316920082e6a90551b488e4599a71eb8` | as packaged in the pinned image, byte-identical to its `WEB-INF/classes/` copy; differs from the source file only where Maven filtering replaced `@project.artifactId@` |
| `crates/frevo-config/packaged/application-cds.yaml` | `hapifhir/hapi-fhir-jpaserver-starter` `src/main/resources/application-cds.yaml` | `377e6eba316920082e6a90551b488e4599a71eb8` | as packaged in the pinned image, byte-identical to its `WEB-INF/classes/` copy |
| `crates/frevo-config/packaged/application-elastic.yaml` | `hapifhir/hapi-fhir-jpaserver-starter` `src/main/resources/application-elastic.yaml` | `377e6eba316920082e6a90551b488e4599a71eb8` | as packaged in the pinned image, byte-identical to its `WEB-INF/classes/` copy |

## Derived `frevo-server` files

One row per file of `crates/frevo-server` derived from upstream source (`add-server-skeleton`, task 22;
design.md section 2). Each file's header names the methods it restates. The crate row above lists
the independent files. Paths are relative to the upstream repository root and were checked against
the pinned commits in `reference/` (`git ls-tree`), except `org.hl7.fhir.core`, which is not cloned
there.

| File | Upstream path | Pinned SHA | Notes |
|---|---|---|---|
| `crates/frevo-server/src/accesslog.rs` | `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/interceptor/LoggingInterceptor.java` (`handleException`, `processingCompletedNormally`, `MyLookup`), `hapi-fhir-base/src/main/java/ca/uhn/fhir/interceptor/api/Pointcut.java` (`SERVER_PROCESSING_COMPLETED_NORMALLY`), `hapi-fhir-base/src/main/java/ca/uhn/fhir/util/UrlUtil.java` (`escapeUrlParam`), `hapi-fhir-base/src/main/java/ca/uhn/fhir/model/primitive/IdDt.java` (`toUnqualified`); `hapifhir/hapi-fhir-jpaserver-starter` `src/main/java/ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.java` (`loggingInterceptor`); `hapifhir/org.hl7.fhir.core` `org.hl7.fhir.r4/src/main/java/org/hl7/fhir/r4/model/IdType.java` (`setParts`, `getValue`) | `7ab4c7c7c49281496faa1b3c2498a652457669ae` (`hapi-fhir`), `377e6eba316920082e6a90551b488e4599a71eb8` (starter), `73c432b5f43ddbce979978a760ec4aa81e929094` (`org.hl7.fhir.core`) | `org.hl7.fhir.core` is pinned in `reference/PINS.md` but not cloned in this worktree, so the `IdType` path is the one `frevo-path`'s `src/eval/navigate.rs` cites, unverified here. commons-text `StringSubstitutor`, logback's abbreviator and Spring Boot's console pattern are restated from documentation and the records, not ported (implementation-notes.md, task 19, note 8) |
| `crates/frevo-server/src/address.rs` | `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/{IncomingRequestAddressStrategy,ApacheProxyAddressStrategy,HardcodedServerAddressStrategy,RestfulServer}.java` (`getServerBaseForRequest`); `hapifhir/hapi-fhir-jpaserver-starter` `src/main/java/ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.java`; `spring-projects/spring-framework` `spring-web/src/main/java/org/springframework/web/util/{ForwardedHeaderUtils,UriComponentsBuilder}.java`, `spring-web/src/main/java/org/springframework/http/server/ServletServerHttpRequest.java` (`getURI`, `getHeaders`), `spring-core/src/main/java/org/springframework/util/StringUtils.java` (`hasText`, `tokenizeToStringArray`); `spring-projects/spring-boot` `spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/web/embedded/TomcatWebServerFactoryCustomizer.java` (`customizeRemoteIpValve`, `getOrDeduceUseForwardHeaders`) | `7ab4c7c7c49281496faa1b3c2498a652457669ae`, `377e6eba316920082e6a90551b488e4599a71eb8`, `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522`, `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4` | Tomcat 10.1.54's `RemoteIpValve`, `StringUtils.splitCommaSeparated` and `Request.getRequestURL` are not in `reference/`; restated from the upstream tag and the differential record |
| `crates/frevo-server/src/capability.rs` | `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/provider/ServerCapabilityStatementProvider.java`, `hapi-fhir-jpaserver-base/src/main/java/ca/uhn/fhir/jpa/provider/JpaCapabilityStatementProvider.java`, `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/{RestfulServerConfiguration,util/ResourceSearchParams}.java`, `hapi-fhir-jpaserver-searchparam/src/main/java/ca/uhn/fhir/jpa/searchparam/registry/ReadOnlySearchParamCache.java`, `hapi-fhir-base/src/main/java/ca/uhn/fhir/context/RuntimeResourceDefinition.java` (`getResourceProfile`); `hapifhir/hapi-fhir-jpaserver-starter` `src/main/java/ca/uhn/fhir/jpa/starter/common/{StarterJpaConfig,FhirServerConfigCommon}.java` | `7ab4c7c7c49281496faa1b3c2498a652457669ae`, `377e6eba316920082e6a90551b488e4599a71eb8` | compact JSON bytes from a start-up template; identity strings DEV-0040, formats DEV-0039 |
| `crates/frevo-server/src/capability/cache.rs` | `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/method/ConformanceMethodBinding.java`, `hapi-fhir-base/src/main/java/ca/uhn/fhir/rest/api/CacheControlDirective.java` | `7ab4c7c7c49281496faa1b3c2498a652457669ae` | the cache holds encoded bytes; regeneration is a runtime task |
| `crates/frevo-server/src/cors.rs` | `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/interceptor/CorsInterceptor.java`; `hapifhir/hapi-fhir-jpaserver-starter` `src/main/java/ca/uhn/fhir/jpa/starter/{common/StarterJpaConfig,AppProperties}.java`; `spring-projects/spring-framework` `spring-web/src/main/java/org/springframework/web/cors/{CorsConfiguration,DefaultCorsProcessor,CorsUtils}.java` | `7ab4c7c7c49281496faa1b3c2498a652457669ae`, `377e6eba316920082e6a90551b488e4599a71eb8`, `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522` | configuration resolved once at start-up |
| `crates/frevo-server/src/cors/uri.rs` | `spring-projects/spring-framework` `spring-web/src/main/java/org/springframework/web/util/{RfcUriParser,HierarchicalUriComponents}.java` | `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522` | the parser's states as one match; logging dropped |
| `crates/frevo-server/src/error.rs` | `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/interceptor/ExceptionHandlingInterceptor.java`, `hapi-fhir-base/src/main/java/ca/uhn/fhir/rest/server/exceptions/{InvalidRequestException,ResourceNotFoundException,MethodNotAllowedException,InternalErrorException}.java` | `7ab4c7c7c49281496faa1b3c2498a652457669ae` | one error value, one fixed JSON layout |
| `crates/frevo-server/src/listen.rs` | `spring-projects/spring-boot` `spring-boot-project/spring-boot/src/main/java/org/springframework/boot/web/{embedded/tomcat/TomcatServletWebServerFactory,servlet/error/DefaultErrorAttributes}.java`, `spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/web/{embedded/TomcatWebServerFactoryCustomizer,servlet/error/BasicErrorController,servlet/error/ErrorMvcAutoConfiguration}.java`; `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/RestfulServer.java` (`service`, `getRequestPath`), `hapi-fhir-base/src/main/java/ca/uhn/fhir/rest/api/RequestTypeEnum.java` | `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`, `7ab4c7c7c49281496faa1b3c2498a652457669ae` | Tomcat 10.1's request-line checks, decoding, context mapping and error pages are not in `reference/`; reproduced from the differential record |
| `crates/frevo-server/src/negotiate.rs` | `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/RestfulServerUtils.java`, `hapi-fhir-base/src/main/java/ca/uhn/fhir/rest/api/EncodingEnum.java`; `hapifhir/hapi-fhir-jpaserver-starter` `src/main/java/ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.java` (`setDefaultPrettyPrint`, `setDefaultResponseEncoding`) | `7ab4c7c7c49281496faa1b3c2498a652457669ae`, `377e6eba316920082e6a90551b488e4599a71eb8` | `Float.parseFloat` restated; non-JSON encodings DEV-0039 |
| `crates/frevo-server/src/params/decode.rs` | `hapifhir/hapi-fhir` `hapi-fhir-base/src/main/java/ca/uhn/fhir/util/UrlUtil.java` (`unescape`, `isNeedsSanitization`, `sanitizeUrlPart`) | `7ab4c7c7c49281496faa1b3c2498a652457669ae` | `URLDecoder`, the container's parameter decoding, `Integer.parseInt` and `Character.isWhitespace` restated, no JDK or Tomcat code |
| `crates/frevo-server/src/params/mod.rs` | `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/{RestfulServer,servlet/ServletRequestDetails}.java`, `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/api/server/RequestDetails.java`, `hapi-fhir-base/src/main/java/ca/uhn/fhir/util/{UrlUtil,StringUtil}.java` | `7ab4c7c7c49281496faa1b3c2498a652457669ae` | the servlet container's map from the differential record (server.params.005) |
| `crates/frevo-server/src/pipeline.rs` | `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/{RestfulServer,ServletRequestTracing}.java`; `hapifhir/hapi-fhir-jpaserver-starter` `src/main/java/ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.java` (the interceptors' order) | `7ab4c7c7c49281496faa1b3c2498a652457669ae`, `377e6eba316920082e6a90551b488e4599a71eb8` | `handleRequest` as a fixed stage sequence; `X-Powered-By` product name DEV-0040 |
| `crates/frevo-server/src/respond.rs` | `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/{RestfulServerUtils,servlet/ServletRestfulResponse}.java`, `hapi-fhir-base/src/main/java/ca/uhn/fhir/parser/json/jackson/JacksonWriter.java` | `7ab4c7c7c49281496faa1b3c2498a652457669ae` | Jackson's `DefaultPrettyPrinter` (`jackson-core` 2.21.6, pinned in `reference/PINS.md`) restated as re-indentation from the record; gzip via `flate2` (ADR 0008) |
| `crates/frevo-server/src/route.rs` | `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/{RestfulServer,ResourceBinding,method/ConformanceMethodBinding,method/PageMethodBinding,method/ReadMethodBinding,provider/ServerCapabilityStatementProvider}.java`, `hapi-fhir-base/src/main/java/ca/uhn/fhir/util/UrlPathTokenizer.java` | `7ab4c7c7c49281496faa1b3c2498a652457669ae` | over this change's fixed wiring |
| `crates/frevo-server/src/start/application.rs` | `spring-projects/spring-boot` `spring-boot-project/spring-boot/src/main/java/org/springframework/boot/{ApplicationProperties,Banner,WebApplicationType}.java` | `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4` | descriptor table |
| `crates/frevo-server/src/start/convert.rs` | `spring-projects/spring-boot` `spring-boot-project/spring-boot/src/main/java/org/springframework/boot/convert/{InetAddressFormatter,StringToDataSizeConverter,NumberToDataSizeConverter}.java`; `spring-projects/spring-framework` `spring-core/src/main/java/org/springframework/util/unit/{DataSize,DataUnit}.java`, `spring-core/src/main/java/org/springframework/core/convert/{TypeDescriptor,support/StringToCharsetConverter,support/NumberToCharacterConverter}.java`, `spring-beans/src/main/java/org/springframework/beans/propertyeditors/CharacterEditor.java` | `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4`, `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522` | `Charset.checkName`, `Integer.parseInt` and `InetAddress.getByName` restated, no JDK code |
| `crates/frevo-server/src/start/lifecycle.rs` | `spring-projects/spring-boot` `spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/context/{LifecycleProperties,LifecycleAutoConfiguration}.java` | `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4` | descriptor table; in the pinned commit, outside the sparse checkout's working tree |
| `crates/frevo-server/src/start/mod.rs` | `spring-projects/spring-boot` `spring-boot-project/spring-boot/src/main/java/org/springframework/boot/{SpringApplication,context/properties/source/ConfigurationPropertySourcesPropertyResolver,diagnostics/analyzer/InvalidConfigurationPropertyValueFailureAnalyzer,diagnostics/analyzer/PortInUseFailureAnalyzer}.java`, `spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/web/ServerProperties.java` (`Servlet.setContextPath`) | `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4` | the start as a sequence of checks in HAPI's order |
| `crates/frevo-server/src/start/report.rs` | `spring-projects/spring-boot` `spring-boot-project/spring-boot/src/main/java/org/springframework/boot/{diagnostics/LoggingFailureAnalysisReporter,diagnostics/analyzer/InvalidConfigurationPropertyValueFailureAnalyzer,logging/LoggingSystemProperties}.java`, `spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/logging/ConditionEvaluationReportLogger.java` | `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4` | configuration-related events only (DEV-0033) |
| `crates/frevo-server/src/start/server_properties.rs` | `spring-projects/spring-boot` `spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/web/{ServerProperties,ErrorProperties}.java`, `spring-boot-project/spring-boot/src/main/java/org/springframework/boot/web/server/{Ssl,Compression,Http2,Cookie,Shutdown}.java`, `spring-boot-project/spring-boot/src/main/java/org/springframework/boot/web/servlet/server/{Encoding,Jsp,Session,SessionStoreDirectory}.java` | `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4` | descriptor tables |
| `crates/frevo-server/src/start/wiring.rs` | `hapifhir/hapi-fhir-jpaserver-starter` `src/main/java/ca/uhn/fhir/jpa/starter/{common/StarterJpaConfig,validation/VersionedUrlFallbackConfig}.java`; `hapifhir/hapi-fhir` `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/{HardcodedServerAddressStrategy,interceptor/LoggingInterceptor}.java` (`setLoggerName`, `setMessageFormat`, `setErrorMessageFormat`; the constructor's `Validate.notBlank`); `spring-projects/spring-boot` `spring-boot-project/spring-boot/src/main/java/org/springframework/boot/{SpringApplication,BeanDefinitionLoader,web/servlet/server/AbstractServletWebServerFactory,web/server/WebServerSslBundle,web/reactive/context/ReactiveWebServerApplicationContext,diagnostics/analyzer/BeanCurrentlyInCreationFailureAnalyzer,web/context/MissingWebServerFactoryBeanFailureAnalyzer}.java`, `spring-boot-project/spring-boot-autoconfigure/src/main/java/org/springframework/boot/autoconfigure/diagnostics/analyzer/NoSuchBeanDefinitionFailureAnalyzer.java` | `377e6eba316920082e6a90551b488e4599a71eb8`, `7ab4c7c7c49281496faa1b3c2498a652457669ae`, `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4` | no bean is created; each recorded failure is a function of the configuration |

## Independent `frevo-server` files

These files carry a note of origin instead of a derived-file header: they restate observable behaviour
of the pinned HAPI FHIR JPA Server Starter 8.12.0 image (Java 21) from its records and from
documentation, and no upstream or JDK code is translated. They are listed so that the crate row's
"independent" claim is checkable file by file.

| File | Source of the behaviour | Notes |
|---|---|---|
| `crates/frevo-server/src/params/form.rs` | the config-roundtrip records `server.params.005-l` to `-p` of the pinned image | The form body of a `PUT`, `PATCH` or `DELETE` with gate `tester` off, parsed as Spring's `FormContentFilter` and `FormHttpMessageConverter` parse it. Those two classes are in `reference/spring-framework` at `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522` (`spring-web/src/main/java/org/springframework/web/filter/FormContentFilter.java`, `.../http/converter/FormHttpMessageConverter.java`, checked with `git ls-tree`), although the file's header says they are not in `reference/`; the file was written from the records and translates neither. If it is ever changed to follow their code, it becomes a derived file and gets a row above |
| `crates/frevo-server/src/backtrack.rs` | record `server.address.008-j` of the pinned image and the `java.util.regex.Pattern` API documentation | A backtracking matcher for the Java regular expressions the `regex` crate cannot compile (lookaround, backreferences), for Tomcat's `internal-proxies` and `trusted-proxies`; no JDK code |
| `crates/frevo-server/src/params/gzip.rs` | RFC 1952 and the recorded outcomes of `java.util.zip.GZIPInputStream` | The header cites `ServletRequestDetails.getByteStreamRequestContents` (`hapi-fhir` at `7ab4c7c7c49281496faa1b3c2498a652457669ae`) only for where HAPI reads the stream; no code of it is restated |
| `crates/frevo-server/src/params/java_map.rs` | `harness/server-probe/hashmap-order.json`, the iteration order the pinned image's JVM wrote | A model of `java.util.HashMap<String, ?>` bucket order; no JDK code |

## Derived harness files

| File | Upstream path | Pinned SHA | Notes |
|---|---|---|---|
| `harness/hapi-fhirpath-results/src/main/java/dev/frevo/harness/HapiFhirPathResults.java` | `hapifhir/org.hl7.fhir.core` `org.hl7.fhir.r4/src/test/java/org/hl7/fhir/r4/test/FHIRPathTests.java` | `73c432b5f43ddbce979978a760ec4aa81e929094` | Apache-2.0. Test body kept; JUnit parameterisation replaced by a catch-per-case loop that writes JSON. Used only to record HAPI's measured results (`oracles/fhirpath/hapi-8.12.0-results.json`); not shipped. |
